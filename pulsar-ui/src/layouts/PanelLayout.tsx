import { Head, Link, router, usePage } from '@inertiajs/react';
import { Check, ChevronsUpDown, KeyRound, LogOut, PanelLeftClose, PanelLeftOpen, Sparkles } from 'lucide-react';
import { type ReactNode, useEffect, useState } from 'react';
import { toast } from 'sonner';

import { type AssistantContext, AssistantPanel } from '@/components/AssistantPanel';
import { Breadcrumbs } from '@/components/Breadcrumbs';
import { filterParams } from '@/components/FilterMenu';
import { GlobalSearch } from '@/components/GlobalSearch';
import { NotificationBell } from '@/components/NotificationBell';
import { SidebarNav } from '@/components/SidebarNav';
import { ThemeMenu } from '@/components/ThemeMenu';
import { Button } from '@/components/ui/button';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { Toaster } from '@/components/ui/sonner';
import type { Breadcrumb, Filter, SharedProps, TeamContext } from '@/protocol';

function TeamSwitcher({ team, path, collapsed }: { team: TeamContext; path: string; collapsed: boolean }) {
    const [open, setOpen] = useState(false);
    const label = team.current?.label ?? 'Choose a team';
    const many = team.options.length > 1;
    const shape = collapsed
        ? 'mx-auto size-8 justify-center'
        : 'h-8 w-full px-2';
    const face = (
        <>
            <span aria-hidden="true" className="grid size-5 shrink-0 place-items-center rounded-sm border bg-background text-[10px] font-semibold">
                {initials(label)}
            </span>
            {!collapsed && <span className="min-w-0 flex-1 truncate text-left">{label}</span>}
            {!collapsed && many && <ChevronsUpDown aria-hidden="true" className="size-3.5 shrink-0 text-muted-foreground" />}
        </>
    );

    if (!many) {
        return <div title={label} className={`flex items-center gap-2 text-[13px] font-medium ${shape}`}>{face}</div>;
    }

    return (
        <Popover open={open} onOpenChange={setOpen}>
            <PopoverTrigger asChild>
                <button
                    type="button"
                    aria-label={`Team: ${label}`}
                    title={label}
                    className={`flex items-center gap-2 rounded-md text-[13px] font-medium outline-none hover:bg-sidebar-accent focus-visible:ring-1 focus-visible:ring-ring ${shape}`}
                >
                    {face}
                </button>
            </PopoverTrigger>
            <PopoverContent
                side={collapsed
                    ? 'right'
                    : 'bottom'}
                align="start"
                className="w-56 rounded-md p-1"
            >
                <ul aria-label="Teams" className="grid">
                    {team.options.map((option) => {
                        const chosen = option.id === team.current?.id;

                        return (
                            <li key={option.id}>
                                <button
                                    type="button"
                                    aria-current={chosen
                                        ? 'true'
                                        : undefined}
                                    onClick={() => {
                                        setOpen(false);
                                        if (!chosen) {
                                            router.post(`${path}/team`, { team: option.id });
                                        }
                                    }}
                                    className="flex w-full items-center gap-2 rounded-sm px-2.5 py-1.5 text-left text-[13px] outline-none hover:bg-muted focus-visible:bg-muted"
                                >
                                    <span className="min-w-0 flex-1 truncate">{option.label}</span>
                                    {chosen && <Check aria-hidden="true" className="size-3.5 shrink-0" />}
                                </button>
                            </li>
                        );
                    })}
                </ul>
            </PopoverContent>
        </Popover>
    );
}

function assistantContext(props: Record<string, unknown>): AssistantContext {
    const resource = props.resource as { key?: string } | undefined;
    const record = props.record as { id?: number } | undefined;
    const filters = Array.isArray(props.filters)
        ? filterParams(props.filters as Filter[])
        : {};
    const named = Object.fromEntries(Object.entries(filters).map(([name, value]) => [name.replace(/^filter_/, ''), value]));

    return {
        resource: resource?.key ?? '',
        record: record?.id ?? null,
        search: typeof props.search === 'string'
            ? props.search
            : '',
        filters: named,
    };
}

function initials(text: string) {
    return text
        .split(/\s+/)
        .filter(Boolean)
        .slice(0, 2)
        .map((word) => word[0]?.toUpperCase())
        .join('');
}

function UserMenu({ name, email, tokensUrl, logout }: { name?: string; email?: string; tokensUrl: string | null; logout: () => void }) {
    return (
        <Popover>
            <PopoverTrigger asChild>
                <button type="button" aria-label="Account" className="flex shrink-0 items-center gap-2 rounded-md py-1 pr-2 pl-1 text-[13px] hover:bg-muted">
                    <span aria-hidden="true" className="grid size-7 shrink-0 place-items-center rounded-md bg-foreground text-[11px] font-semibold text-background">
                        {initials(name ?? '?')}
                    </span>
                    {name && <span className="hidden max-w-32 truncate font-medium whitespace-nowrap xl:inline">{name}</span>}
                    <ChevronsUpDown aria-hidden="true" className="size-3.5 text-muted-foreground" />
                </button>
            </PopoverTrigger>
            <PopoverContent align="end" className="w-60 rounded-md p-1">
                {(name || email) && (
                    <div className="border-b px-2.5 pt-1.5 pb-2.5">
                        {name && <p className="text-sm font-medium">{name}</p>}
                        {email && <p className="truncate text-xs text-muted-foreground">{email}</p>}
                    </div>
                )}
                <div className="grid pt-1.5">
                    {tokensUrl && (
                        <Link href={tokensUrl} className="flex items-center gap-2 rounded-sm px-2.5 py-1.5 text-[13px] hover:bg-muted">
                            <KeyRound aria-hidden="true" className="size-4 text-muted-foreground" />
                            API tokens
                        </Link>
                    )}
                    <button type="button" onClick={logout} className="flex items-center gap-2 rounded-sm px-2.5 py-1.5 text-left text-[13px] hover:bg-muted">
                        <LogOut aria-hidden="true" className="size-4 text-muted-foreground" />
                        Sign out
                    </button>
                </div>
            </PopoverContent>
        </Popover>
    );
}

const sidebarKey = 'panel.sidebar';

type PanelLayoutProps = {
    title: string;
    breadcrumbs?: Breadcrumb[];
    actions?: ReactNode;
    children: ReactNode;
};

export default function PanelLayout({ title, breadcrumbs, actions, children }: PanelLayoutProps) {
    const page = usePage<SharedProps>();
    const { panel, auth, navigation, team, notifications } = page.props;
    const flashed = page.flash?.toast;
    const [assisting, setAssisting] = useState(false);
    const [collapsed, setCollapsed] = useState(() => window.localStorage.getItem(sidebarKey) === 'collapsed');

    function toggleSidebar() {
        const next = !collapsed;
        setCollapsed(next);
        window.localStorage.setItem(sidebarKey, next
            ? 'collapsed'
            : 'expanded');
    }

    useEffect(() => {
        if (typeof flashed === 'string') {
            toast(flashed);
        }
    }, [flashed]);

    return (
        <div className="flex min-h-screen bg-canvas">
            <Head title={`${title} · ${panel.name}`} />
            <aside
                className={collapsed
                    ? 'sticky top-0 flex h-screen w-14 shrink-0 flex-col border-r border-sidebar-border bg-sidebar transition-[width]'
                    : 'sticky top-0 flex h-screen w-60 shrink-0 flex-col border-r border-sidebar-border bg-sidebar transition-[width]'}
            >
                <div className={collapsed
                    ? 'flex h-12 items-center justify-center'
                    : 'flex h-12 items-center px-5'}>
                    <Link href={panel.path} title={panel.name} className="flex items-center gap-2.5 text-[14px] font-semibold tracking-tight">
                        <span aria-hidden="true" className="grid size-6 place-items-center rounded-md bg-primary text-[12px] font-bold text-primary-foreground">
                            {initials(panel.name).slice(0, 1)}
                        </span>
                        <span className={collapsed
                            ? 'sr-only'
                            : undefined}>{panel.name}</span>
                    </Link>
                </div>
                {team && (
                    <div className={collapsed
                        ? 'pb-2'
                        : 'px-3 pb-2'}>
                        <TeamSwitcher team={team} path={panel.path} collapsed={collapsed} />
                    </div>
                )}
                <SidebarNav items={navigation} url={page.url} home={panel.path} collapsed={collapsed} />
            </aside>
            <div className="flex min-w-0 flex-1 flex-col">
                <header className="sticky top-0 z-30 flex h-12 items-center gap-3 border-b bg-background/90 px-6 backdrop-blur">
                    <Button
                        type="button"
                        variant="ghost"
                        size="icon"
                        className="-ml-3 size-8 text-muted-foreground"
                        aria-label={collapsed
                            ? 'Expand sidebar'
                            : 'Collapse sidebar'}
                        title={collapsed
                            ? 'Expand sidebar'
                            : 'Collapse sidebar'}
                        onClick={toggleSidebar}
                    >
                        {collapsed
                            ? <PanelLeftOpen aria-hidden="true" className="size-4" />
                            : <PanelLeftClose aria-hidden="true" className="size-4" />}
                    </Button>
                    <nav aria-label="Breadcrumb" className="flex min-w-0 flex-1 items-center gap-1.5 overflow-hidden text-[13px] whitespace-nowrap">
                        {breadcrumbs
                            ? <Breadcrumbs items={breadcrumbs} />
                            : <span aria-current="page" className="truncate text-muted-foreground">{title}</span>}
                    </nav>
                    <div className="ml-auto flex min-w-0 items-center gap-2">
                        <div className="w-44 min-w-32 shrink xl:w-56 2xl:w-72">
                            <GlobalSearch panelPath={panel.path} />
                        </div>
                        {panel.ai_url && (
                            <Button
                                type="button"
                                variant="outline"
                                size="sm"
                                aria-label="Assistant"
                                title="Assistant"
                                className="shrink-0"
                                onClick={() => setAssisting((open) => !open)}
                            >
                                <Sparkles aria-hidden="true" className="size-4" />
                                <span className="hidden xl:inline">Assistant</span>
                            </Button>
                        )}
                        <ThemeMenu />
                        {notifications && (
                            <NotificationBell
                                config={notifications}
                                live={panel.live}
                                team={team}
                                panelPath={panel.path}
                            />
                        )}
                        <UserMenu
                            name={auth.user?.name}
                            email={auth.user?.email}
                            tokensUrl={panel.tokens_url}
                            logout={() => router.post(`${panel.path}/logout`)}
                        />
                    </div>
                </header>
                <div className="flex min-w-0 flex-1">
                    <main className="min-w-0 flex-1 px-6 py-5">
                        <div>
                            <div className="mb-4 flex min-h-8 flex-wrap items-center justify-between gap-3">
                                <h1 className="text-lg font-semibold tracking-tight">{title}</h1>
                                {actions && <div className="flex flex-wrap items-center gap-2">{actions}</div>}
                            </div>
                            {children}
                        </div>
                    </main>
                    {assisting && panel.ai_url && (
                        <AssistantPanel
                            url={panel.ai_url}
                            panelPath={panel.path}
                            context={assistantContext(page.props as unknown as Record<string, unknown>)}
                            onClose={() => setAssisting(false)}
                        />
                    )}
                </div>
            </div>
            <Toaster />
        </div>
    );
}
