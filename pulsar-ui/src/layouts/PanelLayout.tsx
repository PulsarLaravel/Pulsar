import { Head, Link, router, usePage } from '@inertiajs/react';
import { type ReactNode, useEffect, useState } from 'react';
import { toast } from 'sonner';

import { type AssistantContext, AssistantPanel } from '@/components/AssistantPanel';
import { filterParams } from '@/components/FilterBar';
import { GlobalSearch } from '@/components/GlobalSearch';
import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';
import { Toaster } from '@/components/ui/sonner';
import type { Filter, SharedProps, TeamContext } from '@/protocol';

function TeamSwitcher({ team, path }: { team: TeamContext; path: string }) {
    if (team.options.length < 2) {
        return <span className="mb-4 text-sm text-muted-foreground">{team.current?.label}</span>;
    }

    return (
        <NativeSelect
            aria-label="Team"
            className="mb-4"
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
        <div className="flex min-h-screen bg-background">
            <Head title={`${title} · ${panel.name}`} />
            <aside className="flex w-60 shrink-0 flex-col border-r bg-sidebar p-4">
                <Link href={panel.path} className="mb-6 text-lg font-semibold">
                    {panel.name}
                </Link>
                {auth.user && <GlobalSearch panelPath={panel.path} />}
                {team && <TeamSwitcher team={team} path={panel.path} />}
                <nav className="flex flex-col gap-1">
                    {navigation.map((item) => (
                        <Link key={item.key} href={item.href} className="rounded-md px-3 py-2 text-sm hover:bg-sidebar-accent">
                            {item.label}
                        </Link>
                    ))}
                </nav>
                {auth.user && (
                    <div className="mt-auto flex flex-col gap-2 border-t pt-4 text-sm">
                        <span className="font-medium">{auth.user.name}</span>
                        {panel.tokens_url && (
                            <Link href={panel.tokens_url} className="text-muted-foreground underline-offset-4 hover:underline">
                                API tokens
                            </Link>
                        )}
                        <Button variant="outline" size="sm" onClick={() => router.post(`${panel.path}/logout`)}>
                            Sign out
                        </Button>
                    </div>
                )}
            </aside>
            <main className="flex-1 p-8">
                <div className="mb-6 flex items-center justify-between gap-4">
                    <h1 className="text-2xl font-semibold">{title}</h1>
                    {panel.ai_url && auth.user && (
                        <Button type="button" variant="outline" onClick={() => setAssisting((open) => !open)}>
                            Assistant
                        </Button>
                    )}
                </div>
                {children}
            </main>
            {assisting && panel.ai_url && (
                <AssistantPanel
                    url={panel.ai_url}
                    panelPath={panel.path}
                    context={assistantContext(page.props as unknown as Record<string, unknown>)}
                    onClose={() => setAssisting(false)}
                />
            )}
            <Toaster />
        </div>
    );
}
