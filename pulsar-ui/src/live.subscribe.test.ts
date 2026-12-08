import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { PanelLive } from '@/protocol';

import { forgetLive, rememberLive, subscribePrivate } from './live';

type Handler = (...args: never[]) => void;

const fake = vi.hoisted(() => ({
    state: 'connecting',
    alreadySubscribed: false,
    connectionHandlers: new Map<string, Set<(...args: never[]) => void>>(),
    channelCallbacks: {} as Record<string, (...args: never[]) => void>,
    privateNames: [] as string[],
    left: [] as string[],
    pusherChannelNames: [] as string[],
}));

vi.mock('laravel-echo', () => ({
    default: class {
        connector = {
            pusher: {
                connection: {
                    get state() {
                        return fake.state;
                    },
                    bind(name: string, handler: Handler) {
                        const handlers = fake.connectionHandlers.get(name) ?? new Set();
                        handlers.add(handler);
                        fake.connectionHandlers.set(name, handlers);
                    },
                    unbind(name: string, handler: Handler) {
                        fake.connectionHandlers.get(name)?.delete(handler);
                    },
                },
                channel(name: string) {
                    fake.pusherChannelNames.push(name);

                    return fake.alreadySubscribed
                        ? { subscribed: true }
                        : undefined;
                },
            },
        };

        private(name: string) {
            fake.privateNames.push(name);
            const channel = {
                subscribed(callback: Handler) {
                    fake.channelCallbacks.subscribed = callback;

                    return channel;
                },
                error(callback: Handler) {
                    fake.channelCallbacks.error = callback;

                    return channel;
                },
                listen(event: string, callback: Handler) {
                    fake.channelCallbacks[event] = callback;

                    return channel;
                },
            };

            return channel;
        }

        leave(name: string) {
            fake.left.push(name);
        }

        disconnect() {}
    },
}));

const live: PanelLive = { key: 'key', host: 'localhost', port: 8080, scheme: 'http', auth_endpoint: '/admin/broadcasting/auth' };

function changeState(current: string) {
    fake.state = current;
    fake.connectionHandlers.get('state_change')?.forEach((handler) => (handler as (change: { current: string }) => void)({ current }));
}

beforeEach(() => {
    fake.state = 'connecting';
    fake.alreadySubscribed = false;
    fake.connectionHandlers.clear();
    fake.channelCallbacks = {};
    fake.privateNames = [];
    fake.left = [];
    fake.pusherChannelNames = [];
    rememberLive(live);
});

afterEach(() => forgetLive());

test('a successful subscription reports connected and events reach the listener', () => {
    const onEvent = vi.fn();
    const onState = vi.fn();

    subscribePrivate('panel.notifications.7', 'panel.notified', onEvent, onState);

    expect(fake.privateNames).toEqual(['panel.notifications.7']);
    expect(onState).not.toHaveBeenCalled();
    changeState('connected');
    expect(onState).not.toHaveBeenCalled();

    fake.channelCallbacks.subscribed();
    expect(onState).toHaveBeenLastCalledWith(true);

    fake.channelCallbacks['.panel.notified']();
    expect(onEvent).toHaveBeenCalledTimes(1);
});

test('a refused subscription reports not connected', () => {
    const onState = vi.fn();
    subscribePrivate('panel.notifications.7', 'panel.notified', () => {}, onState);

    fake.channelCallbacks.error();

    expect(onState).toHaveBeenLastCalledWith(false);
    expect(onState).not.toHaveBeenCalledWith(true);
});

test('leaving the connected state reports not connected until the channel subscribes again', () => {
    const onState = vi.fn();
    subscribePrivate('panel.notifications.7', 'panel.notified', () => {}, onState);
    changeState('connected');
    fake.channelCallbacks.subscribed();

    changeState('unavailable');
    expect(onState).toHaveBeenLastCalledWith(false);
    changeState('connecting');
    expect(onState).toHaveBeenLastCalledWith(false);

    changeState('connected');
    expect(onState).toHaveBeenLastCalledWith(false);
    fake.channelCallbacks.subscribed();
    expect(onState).toHaveBeenLastCalledWith(true);
});

test('a channel already subscribed on a live connection reports connected at once', () => {
    fake.state = 'connected';
    fake.alreadySubscribed = true;
    const onState = vi.fn();

    subscribePrivate('panel.notifications.7', 'panel.notified', () => {}, onState);

    expect(fake.pusherChannelNames).toEqual(['private-panel.notifications.7']);
    expect(onState).toHaveBeenCalledWith(true);
});

test('an already subscribed channel on a dropped connection does not report connected', () => {
    fake.state = 'unavailable';
    fake.alreadySubscribed = true;
    const onState = vi.fn();

    subscribePrivate('panel.notifications.7', 'panel.notified', () => {}, onState);

    expect(onState).not.toHaveBeenCalledWith(true);
});

test('stopping unbinds the state handler and leaves the channel', () => {
    const onState = vi.fn();
    const stop = subscribePrivate('panel.notifications.7', 'panel.notified', () => {}, onState);
    expect(fake.connectionHandlers.get('state_change')?.size).toBe(1);

    stop();

    expect(fake.connectionHandlers.get('state_change')?.size).toBe(0);
    expect(fake.left).toEqual(['panel.notifications.7']);
    changeState('unavailable');
    expect(onState).not.toHaveBeenCalled();
});

test('without live settings it reports not connected instead of throwing', () => {
    forgetLive();
    const onState = vi.fn();

    const stop = subscribePrivate('panel.notifications.7', 'panel.notified', () => {}, onState);

    expect(onState).toHaveBeenCalledWith(false);
    expect(() => stop()).not.toThrow();
    expect(fake.privateNames).toEqual([]);
});
