import { router } from '@inertiajs/react';
import { Bell, X } from 'lucide-react';
import { useState } from 'react';

import { navIcons } from '@/components/navIcons';
import {
    AlertDialog,
    AlertDialogAction,
    AlertDialogCancel,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogFooter,
    AlertDialogHeader,
    AlertDialogTitle,
} from '@/components/ui/alert-dialog';
import { Button } from '@/components/ui/button';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { useNotifications } from '@/lib/notifications';
import { cn } from '@/lib/utils';
import type { PanelLive, PanelNotification, PanelNotificationAction, PanelNotifications, TeamContext } from '@/protocol';

type NotificationBellProps = {
    config: PanelNotifications;
    live: PanelLive | null;
    team: TeamContext | null;
    panelPath: string;
};

const typeColours: Record<PanelNotification['type'], string> = {
    info: 'text-muted-foreground',
    success: 'text-emerald-600 dark:text-emerald-400',
    warning: 'text-amber-600 dark:text-amber-400',
    error: 'text-red-600 dark:text-red-400',
};

function ago(timestamp: string, now = Date.now()) {
    const seconds = Math.max(0, Math.round((now - Date.parse(timestamp)) / 1000));
    if (seconds < 60) {
        return 'just now';
    }
    const minutes = Math.floor(seconds / 60);
    if (minutes < 60) {
        return `${minutes} min ago`;
    }
    const hours = Math.floor(minutes / 60);
    if (hours < 24) {
        return `${hours} h ago`;
    }
    const days = Math.floor(hours / 24);
    if (days < 7) {
        return `${days} d ago`;
    }

    return new Date(timestamp).toLocaleDateString();
}

function insidePanel(url: string, panelPath: string) {
    return url === panelPath || url.startsWith(`${panelPath}/`);
}

function follow(action: PanelNotificationAction, panelPath: string) {
    if (action.new_tab) {
        window.open(action.url, '_blank', 'noopener');
        return;
    }
    if (insidePanel(action.url, panelPath)) {
        router.visit(action.url);
        return;
    }
    window.location.assign(action.url);
}

function newestFirst(items: PanelNotification[]) {
    return [...items].sort((a, b) => b.created_at.localeCompare(a.created_at));
}

export function NotificationBell({ config, live, team, panelPath }: NotificationBellProps) {
    const { unread, items, refresh, markRead, markAllRead, remove, clear } = useNotifications(config, live);
    const [open, setOpen] = useState(false);
    const [confirming, setConfirming] = useState(false);

    function toggle(next: boolean) {
        setOpen(next);
        if (next) {
            void refresh();
        }
    }

    function choose(notification: PanelNotification) {
        if (!notification.read) {
            markRead(notification.id);
        }
        const action = notification.action;
        if (!action) {
            return;
        }
        setOpen(false);
        const elsewhere = notification.team && team?.current && team.current.id !== notification.team.id;
        if (elsewhere && notification.team) {
            router.post(`${panelPath}/team`, { team: notification.team.id }, { onSuccess: () => follow(action, panelPath) });
            return;
        }
        follow(action, panelPath);
    }

    return (
        <>
            <Popover open={open} onOpenChange={toggle}>
                <PopoverTrigger asChild>
                    <Button
                        type="button"
                        variant="ghost"
                        size="icon"
                        aria-label={`Notifications, ${unread} unread`}
                        title="Notifications"
                        className="relative size-8 shrink-0 text-muted-foreground"
                    >
                        <Bell aria-hidden="true" className="size-4" />
                        {unread > 0 && (
                            <span
                                aria-hidden="true"
                                className="absolute top-0.5 right-0.5 flex h-3.5 min-w-3.5 items-center justify-center rounded-[3px] bg-foreground px-0.5 text-[10px] leading-none font-medium text-background tabular-nums"
                            >
                                {unread > 9
                                    ? '9+'
                                    : unread}
                            </span>
                        )}
                    </Button>
                </PopoverTrigger>
                <PopoverContent align="end" className="w-[360px] rounded-md">
                    <div className="flex h-10 items-center gap-1 border-b px-3">
                        <h2 className="mr-auto text-[13px] font-medium">Notifications</h2>
                        <Button
                            type="button"
                            variant="ghost"
                            size="sm"
                            className="h-7 px-2 text-xs text-muted-foreground"
                            disabled={unread === 0}
                            onClick={markAllRead}
                        >
                            Mark all read
                        </Button>
                        <Button
                            type="button"
                            variant="ghost"
                            size="sm"
                            className="h-7 px-2 text-xs text-muted-foreground"
                            disabled={items !== null && items.length === 0}
                            onClick={() => {
                                setOpen(false);
                                setConfirming(true);
                            }}
                        >
                            Clear
                        </Button>
                    </div>
                    {items === null && <p className="px-3 py-6 text-center text-[13px] text-muted-foreground">Loading…</p>}
                    {items?.length === 0 && <p className="px-3 py-6 text-center text-[13px] text-muted-foreground">No notifications.</p>}
                    {items !== null && items.length > 0 && (
                        <ul aria-label="Notifications" className="max-h-[480px] divide-y overflow-y-auto">
                            {newestFirst(items).map((notification) => {
                                const Icon = navIcons[notification.icon] ?? Bell;

                                return (
                                    <li key={notification.id} className="group relative flex hover:bg-muted/60 focus-within:bg-muted/60">
                                        <button
                                            type="button"
                                            onClick={() => choose(notification)}
                                            className="flex min-w-0 flex-1 gap-2.5 px-3 py-2 text-left text-[13px] outline-none"
                                        >
                                            <Icon aria-hidden="true" className={cn('mt-0.5 size-4 shrink-0', typeColours[notification.type])} />
                                            <span className="min-w-0 flex-1">
                                                <span className={cn('block break-words', notification.read
                                                    ? 'text-muted-foreground'
                                                    : 'text-foreground')}
                                                >
                                                    {notification.message}
                                                </span>
                                                <span className="mt-0.5 flex flex-wrap items-center gap-x-1.5 text-xs text-muted-foreground">
                                                    <time dateTime={notification.created_at} title={new Date(notification.created_at).toLocaleString()}>
                                                        {ago(notification.created_at)}
                                                    </time>
                                                    {notification.team && (
                                                        <>
                                                            <span aria-hidden="true">·</span>
                                                            <span>{notification.team.label}</span>
                                                        </>
                                                    )}
                                                    {notification.action && (
                                                        <>
                                                            <span aria-hidden="true">·</span>
                                                            <span className="font-medium text-foreground underline-offset-2 group-hover:underline">
                                                                {notification.action.label}
                                                            </span>
                                                        </>
                                                    )}
                                                </span>
                                            </span>
                                            {!notification.read && (
                                                <span className="mt-1.5 size-1.5 shrink-0 rounded-full bg-foreground">
                                                    <span className="sr-only">Unread</span>
                                                </span>
                                            )}
                                        </button>
                                        <button
                                            type="button"
                                            aria-label="Delete notification"
                                            title="Delete"
                                            onClick={() => remove(notification.id)}
                                            className="mt-1.5 mr-1.5 flex size-6 shrink-0 items-center justify-center rounded-sm text-muted-foreground opacity-0 outline-none group-hover:opacity-100 hover:bg-muted hover:text-foreground focus-visible:opacity-100 focus-visible:ring-1 focus-visible:ring-ring"
                                        >
                                            <X aria-hidden="true" className="size-3.5" />
                                        </button>
                                    </li>
                                );
                            })}
                        </ul>
                    )}
                </PopoverContent>
            </Popover>
            <AlertDialog open={confirming} onOpenChange={setConfirming}>
                <AlertDialogContent>
                    <AlertDialogHeader>
                        <AlertDialogTitle>Clear notifications</AlertDialogTitle>
                        <AlertDialogDescription>This deletes all of your notifications, read or not.</AlertDialogDescription>
                    </AlertDialogHeader>
                    <AlertDialogFooter>
                        <AlertDialogCancel type="button">Cancel</AlertDialogCancel>
                        <AlertDialogAction type="button" onClick={clear}>Clear</AlertDialogAction>
                    </AlertDialogFooter>
                </AlertDialogContent>
            </AlertDialog>
        </>
    );
}
