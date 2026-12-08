import { useCallback, useEffect, useRef, useState } from 'react';
import { toast } from 'sonner';

import { subscribePrivate, xsrfToken } from '@/live';
import type { NotificationList, PanelLive, PanelNotification, PanelNotifications } from '@/protocol';

type Inbox = { unread: number; items: PanelNotification[] | null };

function visible() {
    return document.visibilityState === 'visible';
}

export function useNotifications(config: PanelNotifications, live: PanelLive | null, userId: string) {
    const [inbox, setInbox] = useState<Inbox>({ unread: config.unread, items: null });
    const [connected, setConnected] = useState(false);
    const [shown, setShown] = useState(visible);
    const current = useRef(inbox);
    const latest = useRef(0);
    const { url, poll_seconds: pollSeconds } = config;

    const update = useCallback((next: Inbox) => {
        current.current = next;
        setInbox(next);
    }, []);

    useEffect(() => {
        update({ ...current.current, unread: config.unread });
    }, [config.unread, update]);

    const refresh = useCallback(async () => {
        const request = ++latest.current;
        try {
            const response = await fetch(url, { credentials: 'same-origin', headers: { Accept: 'application/json' } });
            if (!response.ok || request !== latest.current) {
                return;
            }
            const list = (await response.json()) as NotificationList;
            if (request === latest.current) {
                update({ unread: list.unread, items: list.notifications });
            }
        } catch {
            return;
        }
    }, [url, update]);

    const refreshLatest = useRef(refresh);
    refreshLatest.current = refresh;

    useEffect(() => {
        function changed() {
            setShown(visible());
            if (visible()) {
                void refreshLatest.current();
            }
        }
        document.addEventListener('visibilitychange', changed);

        return () => document.removeEventListener('visibilitychange', changed);
    }, []);

    useEffect(() => {
        if (!shown || connected) {
            return;
        }
        const timer = window.setInterval(() => void refreshLatest.current(), pollSeconds * 1000);

        return () => window.clearInterval(timer);
    }, [shown, connected, pollSeconds]);

    useEffect(() => {
        if (!live) {
            return;
        }
        let stop: () => void;
        try {
            stop = subscribePrivate(
                `panel.notifications.${userId}`,
                'panel.notified',
                () => void refreshLatest.current(),
                (now) => {
                    setConnected(now);
                    if (now) {
                        void refreshLatest.current();
                    }
                },
            );
        } catch {
            return;
        }

        return () => {
            stop();
            setConnected(false);
        };
    }, [live, userId]);

    async function write(method: 'POST' | 'DELETE', target: string, optimistic: Inbox, failure: string) {
        const before = current.current;
        latest.current++;
        update(optimistic);
        try {
            const response = await fetch(target, {
                method,
                credentials: 'same-origin',
                headers: { Accept: 'application/json', 'X-XSRF-TOKEN': xsrfToken() },
            });
            if (!response.ok) {
                throw new Error(String(response.status));
            }
            const answer = (await response.json()) as { unread: number };
            update({ ...current.current, unread: answer.unread });
        } catch {
            update(before);
            toast.error(failure);
        }
    }

    function unreadAfter(gone: PanelNotification | undefined) {
        return gone && !gone.read
            ? Math.max(0, current.current.unread - 1)
            : current.current.unread;
    }

    function markRead(id: string) {
        const items = current.current.items ?? [];
        const target = items.find((item) => item.id === id);
        void write('POST', `${url}/${encodeURIComponent(id)}/read`, {
            unread: unreadAfter(target),
            items: items.map((item) => (item.id === id
                ? { ...item, read: true }
                : item)),
        }, 'Could not mark the notification read.');
    }

    function markAllRead() {
        void write('POST', `${url}/read`, {
            unread: 0,
            items: current.current.items?.map((item) => ({ ...item, read: true })) ?? null,
        }, 'Could not mark the notifications read.');
    }

    function remove(id: string) {
        const items = current.current.items ?? [];
        void write('DELETE', `${url}/${encodeURIComponent(id)}`, {
            unread: unreadAfter(items.find((item) => item.id === id)),
            items: items.filter((item) => item.id !== id),
        }, 'Could not delete the notification.');
    }

    function clear() {
        void write('DELETE', url, { unread: 0, items: [] }, 'Could not clear the notifications.');
    }

    return { unread: inbox.unread, items: inbox.items, refresh, markRead, markAllRead, remove, clear };
}
