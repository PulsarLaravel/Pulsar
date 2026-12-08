import { act, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import { subscribePrivate } from '@/live';
import type { PanelLive, PanelNotifications } from '@/protocol';

import { useNotifications } from './notifications';

vi.mock('@/live', () => ({
    subscribePrivate: vi.fn(() => () => {}),
    xsrfToken: () => 'token',
}));

const config: PanelNotifications = { url: '/admin/notifications', channel: 'panel.notifications.k3Xq', unread: 2, poll_seconds: 15 };

const live: PanelLive = {
    key: 'key',
    host: 'localhost',
    port: 8080,
    scheme: 'http',
    auth_endpoint: '/admin/broadcasting/auth',
};

let fetcher: ReturnType<typeof vi.fn>;

function json(data: unknown, status = 200): Response {
    return new Response(JSON.stringify(data), { status, headers: { 'Content-Type': 'application/json' } });
}

function gets() {
    return fetcher.mock.calls.filter(([, init]) => (init?.method ?? 'GET') === 'GET').length;
}

function setVisibility(state: 'visible' | 'hidden') {
    Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => state });
}

beforeEach(() => {
    vi.useFakeTimers();
    setVisibility('visible');
    fetcher = vi.fn(async () => json({ unread: 1, notifications: [] }));
    vi.stubGlobal('fetch', fetcher);
    vi.mocked(subscribePrivate).mockClear();
});

afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
    setVisibility('visible');
});

test('polls when live is off', async () => {
    const { result } = renderHook(() => useNotifications(config, null));

    expect(result.current.unread).toBe(2);
    await act(() => vi.advanceTimersByTimeAsync(15_000));
    expect(gets()).toBe(1);
    expect(fetcher).toHaveBeenCalledWith('/admin/notifications', expect.objectContaining({
        headers: expect.objectContaining({ Accept: 'application/json' }),
    }));
    expect(result.current.unread).toBe(1);
    expect(result.current.items).toEqual([]);

    await act(() => vi.advanceTimersByTimeAsync(15_000));
    expect(gets()).toBe(2);
    expect(subscribePrivate).not.toHaveBeenCalled();
});

test('subscribes to the channel the server names, polls while the socket is down and stops once connected', async () => {
    renderHook(() => useNotifications(config, live));

    expect(subscribePrivate).toHaveBeenCalledWith(
        'panel.notifications.k3Xq',
        'panel.notified',
        expect.any(Function),
        expect.any(Function),
    );
    const onState = vi.mocked(subscribePrivate).mock.calls[0][3];

    act(() => onState(false));
    await act(() => vi.advanceTimersByTimeAsync(15_000));
    expect(gets()).toBe(1);

    await act(async () => onState(true));
    const afterConnect = gets();
    expect(afterConnect).toBe(2);
    await act(() => vi.advanceTimersByTimeAsync(60_000));
    expect(gets()).toBe(afterConnect);

    await act(async () => onState(false));
    await act(() => vi.advanceTimersByTimeAsync(15_000));
    expect(gets()).toBe(afterConnect + 1);
});

test('a ping refreshes the list', async () => {
    const { result } = renderHook(() => useNotifications(config, live));
    const [, , onEvent, onState] = vi.mocked(subscribePrivate).mock.calls[0];
    await act(async () => onState(true));
    const before = gets();

    await act(async () => onEvent());

    expect(gets()).toBe(before + 1);
    expect(result.current.unread).toBe(1);
});

test('does not poll a hidden tab', async () => {
    setVisibility('hidden');
    renderHook(() => useNotifications(config, null));

    await act(() => vi.advanceTimersByTimeAsync(30_000));
    expect(gets()).toBe(0);

    setVisibility('visible');
    await act(async () => document.dispatchEvent(new Event('visibilitychange')));
    expect(gets()).toBe(1);
});

test('writes send the XSRF header, survive an unload and take the unread count from the answer', async () => {
    fetcher.mockImplementation(async (_url: string, init?: RequestInit) => (init?.method === 'POST'
        ? json({ unread: 0 })
        : json({
            unread: 1,
            notifications: [{
                id: 'a',
                message: 'Hi',
                icon: 'bell',
                type: 'info',
                action: null,
                team: null,
                read: false,
                created_at: '2026-12-07T10:00:00Z',
            }],
        })));
    const { result } = renderHook(() => useNotifications(config, null));
    await act(() => result.current.refresh());

    await act(async () => result.current.markRead('a'));

    expect(fetcher).toHaveBeenCalledWith('/admin/notifications/a/read', expect.objectContaining({
        method: 'POST',
        keepalive: true,
        headers: expect.objectContaining({ 'X-XSRF-TOKEN': 'token', Accept: 'application/json' }),
    }));
    expect(result.current.unread).toBe(0);
    expect(result.current.items?.[0].read).toBe(true);
});
