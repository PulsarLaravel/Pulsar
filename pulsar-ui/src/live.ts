import { echoLive } from '@inertiajs/core/echo';
import Echo from 'laravel-echo';
import Pusher from 'pusher-js';

import type { PanelLive } from '@/protocol';

type Authorized = { auth: string; channel_data?: string; shared_secret?: string };

type AuthorizeCallback = (error: Error | null, data: Authorized | null) => void;

let configured: PanelLive | null = null;

let instance: Echo<'reverb'> | null = null;

export function xsrfToken() {
    const cookie = document.cookie
        .split('; ')
        .find((entry) => entry.startsWith('XSRF-TOKEN='));
    if (!cookie) {
        return '';
    }

    return decodeURIComponent(cookie.slice('XSRF-TOKEN='.length));
}

async function authorizeChannel(endpoint: string, socketId: string, channelName: string, callback: AuthorizeCallback) {
    try {
        const response = await fetch(endpoint, {
            method: 'POST',
            credentials: 'same-origin',
            headers: {
                'Accept': 'application/json',
                'Content-Type': 'application/x-www-form-urlencoded',
                'X-XSRF-TOKEN': xsrfToken(),
            },
            body: new URLSearchParams({ socket_id: socketId, channel_name: channelName }).toString(),
        });
        if (!response.ok) {
            callback(new Error(`Subscribing to ${channelName} was refused with ${response.status}.`), null);

            return;
        }
        callback(null, (await response.json()) as Authorized);
    } catch (error) {
        callback(error instanceof Error
            ? error
            : new Error(String(error)), null);
    }
}

export function echoOptions(config: PanelLive) {
    return {
        broadcaster: 'reverb' as const,
        key: config.key,
        wsHost: config.host,
        wsPort: config.port,
        wssPort: config.port,
        forceTLS: config.scheme === 'https',
        enabledTransports: ['ws', 'wss'] as ('ws' | 'wss')[],
        authEndpoint: config.auth_endpoint,
        namespace: false as const,
        Pusher,
        channelAuthorization: {
            endpoint: config.auth_endpoint,
            transport: 'ajax' as const,
            customHandler: ({ socketId, channelName }: { socketId: string; channelName: string }, callback: AuthorizeCallback) => {
                void authorizeChannel(config.auth_endpoint, socketId, channelName, callback);
            },
        },
    };
}

export function rememberLive(config: PanelLive | null | undefined) {
    if (config) {
        configured = config;
    }
}

export function forgetLive() {
    instance?.disconnect();
    configured = null;
    instance = null;
}

export function resolveEcho() {
    if (instance) {
        return instance;
    }
    if (!configured) {
        throw new Error('Live props need the server to share panel.live with the Reverb settings.');
    }
    instance = new Echo(echoOptions(configured) as never) as Echo<'reverb'>;

    return instance;
}

export function liveTransport() {
    return echoLive({ echo: resolveEcho, echoIsConfigured: () => configured !== null }, { resolve: resolveEcho });
}

export function subscribePrivate(
    channel: string,
    event: string,
    onEvent: () => void,
    onState: (connected: boolean) => void,
): () => void {
    let echo: Echo<'reverb'>;
    try {
        echo = resolveEcho();
    } catch {
        onState(false);

        return () => {};
    }
    const connection = echo.connector.pusher.connection;
    const changed = ({ current }: { current: string }) => {
        if (current !== 'connected') {
            onState(false);
        }
    };
    connection.bind('state_change', changed);
    echo.private(channel)
        .subscribed(() => onState(true))
        .error(() => onState(false))
        .listen(`.${event}`, () => onEvent());
    if (connection.state === 'connected' && echo.connector.pusher.channel(`private-${channel}`)?.subscribed) {
        onState(true);
    }

    return () => {
        connection.unbind('state_change', changed);
        echo.leave(channel);
    };
}
