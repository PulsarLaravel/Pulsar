import { router } from '@inertiajs/react';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { toast } from 'sonner';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { PanelNotification, PanelNotifications, TeamContext } from '@/protocol';

import { NotificationBell } from './NotificationBell';

vi.mock('@/live', () => ({
    subscribePrivate: vi.fn(() => () => {}),
    xsrfToken: () => 'token',
}));

vi.mock('sonner', async (original) => ({
    ...(await original<typeof import('sonner')>()),
    toast: { error: vi.fn() },
}));

const config: PanelNotifications = { url: '/admin/notifications', unread: 3, poll_seconds: 15 };

function notification(overrides: Partial<PanelNotification>): PanelNotification {
    return {
        id: 'n',
        message: 'Message',
        icon: 'bell',
        type: 'info',
        action: null,
        team: null,
        read: false,
        created_at: '2026-12-07T10:00:00Z',
        ...overrides,
    };
}

const older = notification({ id: 'older', message: 'Export ready', type: 'success', created_at: '2026-12-07T09:00:00Z', read: true });
const newer = notification({
    id: 'newer',
    message: 'Vehicle FLT-0004 taken out of rotation',
    type: 'warning',
    created_at: '2026-12-07T10:00:00Z',
    action: { label: 'View vehicle', url: '/admin/resources/vehicles/4', new_tab: false },
    team: { id: '1', label: 'North' },
});
const external = notification({
    id: 'external',
    message: 'Report ready',
    created_at: '2026-12-07T09:30:00Z',
    action: { label: 'Download', url: 'https://example.test/report.csv', new_tab: true },
});

let fetcher: ReturnType<typeof vi.fn>;
let writes: Record<string, number>;

function json(data: unknown, status = 200): Response {
    return new Response(JSON.stringify(data), { status, headers: { 'Content-Type': 'application/json' } });
}

beforeEach(() => {
    writes = {};
    fetcher = vi.fn(async (url: string, init?: RequestInit) => {
        const method = init?.method ?? 'GET';
        if (method === 'GET') {
            return json({ unread: 2, notifications: [older, external, newer] });
        }
        const status = writes[`${method} ${url}`] ?? 200;

        return json(status === 200
            ? { unread: 0 }
            : { message: 'Server error.' }, status);
    });
    vi.stubGlobal('fetch', fetcher);
});

afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
});

function renderBell(team: TeamContext | null = null, unread = 3) {
    return render(
        <NotificationBell
            config={{ ...config, unread }}
            live={null}
            userId="1"
            team={team}
            panelPath="/admin"
        />,
    );
}

async function openBell() {
    await userEvent.click(screen.getByRole('button', { name: /^Notifications/ }));

    return screen.findByRole('dialog');
}

test('shows the unread count', () => {
    const { unmount } = renderBell(null, 3);
    const bell = screen.getByRole('button', { name: 'Notifications, 3 unread' });
    expect(bell).toHaveTextContent('3');
    unmount();

    renderBell(null, 12);
    expect(screen.getByRole('button', { name: 'Notifications, 12 unread' })).toHaveTextContent('9+');
});

test('opens the newest first', async () => {
    renderBell();

    await openBell();

    const rows = within(await screen.findByRole('list', { name: 'Notifications' })).getAllByRole('listitem');
    expect(rows.map((row) => within(row).getAllByRole('button')[0].textContent)).toEqual([
        expect.stringContaining('Vehicle FLT-0004 taken out of rotation'),
        expect.stringContaining('Report ready'),
        expect.stringContaining('Export ready'),
    ]);
    expect(within(rows[0]).getByText('North')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Notifications, 2 unread' })).toBeInTheDocument();
});

test('clicking a notification marks it read and follows its action', async () => {
    const visit = vi.spyOn(router, 'visit').mockImplementation(() => undefined as never);
    const open = vi.spyOn(window, 'open').mockImplementation(() => null);
    renderBell();

    await openBell();
    await userEvent.click(screen.getByRole('button', { name: /Vehicle FLT-0004/ }));

    expect(fetcher).toHaveBeenCalledWith('/admin/notifications/newer/read', expect.objectContaining({ method: 'POST' }));
    expect(visit).toHaveBeenCalledWith('/admin/resources/vehicles/4');

    await openBell();
    await userEvent.click(screen.getByRole('button', { name: /Report ready/ }));

    expect(open).toHaveBeenCalledWith('https://example.test/report.csv', '_blank', 'noopener');
});

test('switches team first when the notification is for another team', async () => {
    const visit = vi.spyOn(router, 'visit').mockImplementation(() => undefined as never);
    const post = vi.spyOn(router, 'post').mockImplementation(() => undefined as never);
    renderBell({ current: { id: '2', label: 'South' }, options: [{ id: '1', label: 'North' }, { id: '2', label: 'South' }] });

    await openBell();
    await userEvent.click(screen.getByRole('button', { name: /Vehicle FLT-0004/ }));

    expect(post).toHaveBeenCalledWith('/admin/team', { team: '1' }, expect.objectContaining({ onSuccess: expect.any(Function) }));
    expect(visit).not.toHaveBeenCalled();
    (post.mock.calls[0][2] as { onSuccess: () => void }).onSuccess();
    expect(visit).toHaveBeenCalledWith('/admin/resources/vehicles/4');
});

test('in All it just follows the action', async () => {
    const visit = vi.spyOn(router, 'visit').mockImplementation(() => undefined as never);
    const post = vi.spyOn(router, 'post').mockImplementation(() => undefined as never);
    renderBell({ current: null, options: [{ id: '1', label: 'North' }, { id: '2', label: 'South' }] });

    await openBell();
    await userEvent.click(screen.getByRole('button', { name: /Vehicle FLT-0004/ }));

    expect(post).not.toHaveBeenCalled();
    expect(visit).toHaveBeenCalledWith('/admin/resources/vehicles/4');
});

test('mark all read and clear', async () => {
    renderBell();

    await openBell();
    await userEvent.click(screen.getByRole('button', { name: 'Mark all read' }));

    expect(fetcher).toHaveBeenCalledWith('/admin/notifications/read', expect.objectContaining({ method: 'POST' }));
    expect(screen.getByRole('button', { name: 'Notifications, 0 unread' })).toBeInTheDocument();

    await userEvent.click(screen.getByRole('button', { name: 'Clear' }));
    expect(fetcher).not.toHaveBeenCalledWith('/admin/notifications', expect.objectContaining({ method: 'DELETE' }));
    const dialog = await screen.findByRole('alertdialog');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Clear' }));

    expect(fetcher).toHaveBeenCalledWith('/admin/notifications', expect.objectContaining({ method: 'DELETE' }));
    expect(screen.getByRole('button', { name: 'Notifications, 0 unread' })).toBeInTheDocument();
});

test('delete rolls back on failure', async () => {
    writes['DELETE /admin/notifications/older'] = 500;
    renderBell();

    await openBell();
    const list = await screen.findByRole('list', { name: 'Notifications' });
    const row = within(list).getAllByRole('listitem')[2];
    await userEvent.click(within(row).getByRole('button', { name: 'Delete notification' }));

    await waitFor(() => expect(toast.error).toHaveBeenCalled());
    expect(within(list).getByText('Export ready')).toBeInTheDocument();
    expect(within(list).getAllByRole('listitem')).toHaveLength(3);
});

test('shows an empty list', async () => {
    fetcher.mockImplementation(async () => json({ unread: 0, notifications: [] }));
    renderBell(null, 0);

    await openBell();

    expect(await screen.findByText('No notifications.')).toBeInTheDocument();
});
