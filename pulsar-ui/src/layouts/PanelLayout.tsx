import { Head, Link, router, usePage } from '@inertiajs/react';
import { ChevronsUpDown, KeyRound, LogOut, Sparkles } from 'lucide-react';
import { type ReactNode, useEffect, useState } from 'react';
import { toast } from 'sonner';

import { type AssistantContext, AssistantPanel } from '@/components/AssistantPanel';
import { filterParams } from '@/components/FilterMenu';
import { GlobalSearch } from '@/components/GlobalSearch';
import { SidebarNav } from '@/components/SidebarNav';
import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { Toaster } from '@/components/ui/sonner';
import type { Filter, SharedProps, TeamContext } from '@/protocol';

function TeamSwitcher({ team, path }: { team: TeamContext; path: string }) {
    if (team.options.length < 2) {
        return <span className="block truncate rounded-lg bg-muted px-3 py-2 text-sm font-medium text-muted-foreground">{team.current?.label}</span>;
    }

    return (
        <NativeSelect
            aria-label="Team"
            className="bg-background font-medium"
            value={team.current?.id ?? ''}
            onChange={(event) => router.post(`${path}/team`, { team: event.target.value })}
        >
            {team.options.map((option) => (
                <option key={option.id} value={option.id}>
                    {option.label}
                </option>
            ))}
        </NativeSelect>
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
                <button type="button" aria-label="Account" className="flex items-center gap-2 rounded-full py-1 pr-2 pl-1 text-sm hover:bg-muted">
                    <span aria-hidden="true" className="grid size-8 place-items-center rounded-full bg-primary/10 text-xs font-semibold text-primary">
                        {initials(name ?? '?')}
                    </span>
                    {name && <span className="hidden font-medium sm:inline">{name}</span>}
                    <ChevronsUpDown aria-hidden="true" className="size-3.5 text-muted-foreground" />
                </button>
            </PopoverTrigger>
            <PopoverContent align="end" className="w-60 p-1.5">
                {(name || email) && (
                    <div className="border-b px-2.5 pt-1.5 pb-2.5">
                        {name && <p className="text-sm font-medium">{name}</p>}
                        {email && <p className="truncate text-xs text-muted-foreground">{email}</p>}
                    </div>
                )}
                <div className="grid pt-1.5">
                    {tokensUrl && (
                        <Link href={tokensUrl} className="flex items-center gap-2 rounded-md px-2.5 py-2 text-sm hover:bg-muted">
                            <KeyRound aria-hidden="true" className="size-4 text-muted-foreground" />
                            API tokens
                        </Link>
                    )}
                    <button type="button" onClick={logout} className="flex items-center gap-2 rounded-md px-2.5 py-2 text-left text-sm hover:bg-muted">
                        <LogOut aria-hidden="true" className="size-4 text-muted-foreground" />
                        Sign out
                    </button>
                </div>
            </PopoverContent>
        </Popover>
    );
}

export default function PanelLayout({ title, children }: { title: string; children: ReactNode }) {
    const page = usePage<SharedProps>();
    const { panel, auth, navigation, team } = page.props;
    const flashed = page.flash?.toast;
    const [assisting, setAssisting] = useState(false);

    useEffect(() => {
        if (typeof flashed === 'string') {
            toast(flashed);
        }
    }, [flashed]);

    return (
        <div className="flex min-h-screen bg-canvas">
            <Head title={`${title} · ${panel.name}`} />
            <aside className="sticky top-0 flex h-screen w-64 shrink-0 flex-col border-r border-sidebar-border bg-sidebar">
                <div className="flex h-16 items-center px-5">
                    <Link href={panel.path} className="flex items-center gap-2.5 text-[15px] font-semibold tracking-tight">
                        <span aria-hidden="true" className="grid size-8 place-items-center rounded-lg bg-primary text-sm font-bold text-primary-foreground shadow-sm shadow-primary/30">
                            {initials(panel.name).slice(0, 1)}
                        </span>
                        {panel.name}
                    </Link>
                </div>
                {team && (
                    <div className="px-4 pb-4">
                        <TeamSwitcher team={team} path={panel.path} />
                    </div>
                )}
                <SidebarNav items={navigation} url={page.url} home={panel.path} />
            </aside>
            <div className="flex min-w-0 flex-1 flex-col">
                <header className="sticky top-0 z-30 flex h-16 items-center gap-3 border-b bg-background/80 px-8 backdrop-blur">
                    <div className="w-full max-w-md">
                        <GlobalSearch panelPath={panel.path} />
                    </div>
                    <div className="ml-auto flex items-center gap-2">
                        {panel.ai_url && (
                            <Button type="button" variant="outline" size="sm" onClick={() => setAssisting((open) => !open)}>
                                <Sparkles aria-hidden="true" className="size-4 text-primary" />
                                Assistant
                            </Button>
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
                    <main className="min-w-0 flex-1 px-8 py-8">
                        <div className="mx-auto max-w-7xl">
                            <h1 className="mb-6 text-2xl font-semibold tracking-tight">{title}</h1>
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
