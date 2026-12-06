import { afterEach, describe, expect, it, vi } from 'vitest';

import { echoOptions, forgetLive, rememberLive, resolveEcho } from './live';

const config = { key: 'pulsar-key', host: 'reverb.test', port: 8080, scheme: 'http' as const, auth_endpoint: '/admin/broadcasting/auth' };

afterEach(() => {
    forgetLive();
    vi.restoreAllMocks();
});

describe('echoOptions', () => {
    it('connects to Reverb over plain websockets for http', () => {
        const options = echoOptions(config);

        expect(options).toMatchObject({
            broadcaster: 'reverb',
            key: 'pulsar-key',
            wsHost: 'reverb.test',
            wsPort: 8080,
            wssPort: 8080,
            forceTLS: false,
            enabledTransports: ['ws', 'wss'],
            authEndpoint: '/admin/broadcasting/auth',
        });
    });

    it('forces TLS for https', () => {
        expect(echoOptions({ ...config, scheme: 'https' }).forceTLS).toBe(true);
    });

    it('authorizes channels at the panel endpoint with the XSRF cookie', async () => {
        document.cookie = 'XSRF-TOKEN=token%3Dvalue';
        const fetched = vi.spyOn(globalThis, 'fetch').mockResolvedValue(new Response(JSON.stringify({ auth: 'pulsar-key:signature' }), { status: 200 }));
        const authorize = echoOptions(config).channelAuthorization.customHandler;

        const answer = await new Promise((resolve) => authorize({ socketId: '1234.5678', channelName: 'private-panel.cars' }, (error, data) => resolve({ error, data })));

        expect(answer).toEqual({ error: null, data: { auth: 'pulsar-key:signature' } });
        const [url, init] = fetched.mock.calls[0];
        expect(url).toBe('/admin/broadcasting/auth');
        expect(init?.method).toBe('POST');
        expect((init?.headers as Record<string, string>)['X-XSRF-TOKEN']).toBe('token=value');
        expect(String(init?.body)).toBe('socket_id=1234.5678&channel_name=private-panel.cars');
    });

    it('reports a refused channel to Echo', async () => {
        vi.spyOn(globalThis, 'fetch').mockResolvedValue(new Response('', { status: 403 }));
        const authorize = echoOptions(config).channelAuthorization.customHandler;

        const answer = await new Promise<{ error: Error | null }>((resolve) => authorize({ socketId: '1234.5678', channelName: 'private-panel.roles' }, (error) => resolve({ error })));

        expect(answer.error?.message).toContain('403');
    });
});

describe('resolveEcho', () => {
    it('explains that the server sent no live settings', () => {
        expect(() => resolveEcho()).toThrow('panel.live');
    });

    it('builds one Echo instance from the remembered settings', () => {
        rememberLive(config);

        expect(resolveEcho()).toBe(resolveEcho());
    });
});
