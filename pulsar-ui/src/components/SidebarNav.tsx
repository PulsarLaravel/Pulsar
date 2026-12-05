import { Link } from '@inertiajs/react';
import { ChevronDown } from 'lucide-react';
import { useState } from 'react';

import { navIcons } from '@/components/navIcons';
import type { NavigationItem } from '@/protocol';

const collapsedKey = 'panel.nav.collapsed';

function storedCollapsed(): string[] {
    try {
        const stored = JSON.parse(window.localStorage.getItem(collapsedKey) ?? '[]');

        return Array.isArray(stored)
            ? stored.filter((name): name is string => typeof name === 'string')
            : [];
    } catch {
        return [];
    }
}

function current(url: string, href: string, home: string) {
    const path = url.split('?')[0];
    if (href === home) {
        return path === home;
    }

    return path === href || path.startsWith(`${href}/`);
}

function NavIcon({ item, active }: { item: NavigationItem; active: boolean }) {
    const Icon = item.icon
        ? navIcons[item.icon]
        : undefined;
    if (Icon) {
        return (
            <Icon
                aria-hidden="true"
                className={active
                    ? 'size-4 shrink-0 text-primary'
                    : 'size-4 shrink-0 text-muted-foreground group-hover:text-foreground'}
            />
        );
    }

    return (
        <span
            aria-hidden="true"
            className={active
                ? 'grid size-4 shrink-0 place-items-center rounded bg-primary text-[9px] font-bold text-primary-foreground'
                : 'grid size-4 shrink-0 place-items-center rounded bg-muted text-[9px] font-bold text-muted-foreground'}
        >
            {item.label.slice(0, 1).toUpperCase()}
        </span>
    );
}

function NavLink({ item, url, home }: { item: NavigationItem; url: string; home: string }) {
    const active = current(url, item.href, home);

    return (
        <Link
            href={item.href}
            aria-current={active
                ? 'page'
                : undefined}
            className={active
                ? 'group flex items-center gap-2.5 rounded-lg bg-sidebar-accent px-2.5 py-1.5 text-sm font-medium text-accent-foreground'
                : 'group flex items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-sm text-sidebar-foreground transition-colors hover:bg-muted hover:text-foreground'}
        >
            <NavIcon item={item} active={active} />
            {item.label}
        </Link>
    );
}

function SectionLabel({ children }: { children: string }) {
    return <p className="px-2.5 pt-4 pb-1.5 text-[11px] font-semibold tracking-wider text-muted-foreground/80 uppercase first:pt-1">{children}</p>;
}

type Block = { group: string | null; items: NavigationItem[] };

function blocksOf(items: NavigationItem[]): Block[] {
    const blocks: Block[] = [];
    for (const item of items) {
        const existing = item.group === null
            ? undefined
            : blocks.find((block) => block.group === item.group);
        if (existing) {
            existing.items.push(item);
            continue;
        }
        blocks.push({ group: item.group, items: [item] });
    }

    return blocks;
}

export function SidebarNav({ items, url, home }: { items: NavigationItem[]; url: string; home: string }) {
    const [collapsed, setCollapsed] = useState<string[]>(storedCollapsed);
    const dashboards = items.filter((item) => item.section === 'dashboards');
    const resources = items.filter((item) => item.section === 'resources');

    function toggle(group: string) {
        const next = collapsed.includes(group)
            ? collapsed.filter((name) => name !== group)
            : [...collapsed, group];
        setCollapsed(next);
        window.localStorage.setItem(collapsedKey, JSON.stringify(next));
    }

    return (
        <nav aria-label="Main" className="flex flex-1 flex-col gap-0.5 overflow-y-auto px-3 pb-6">
            {dashboards.length > 0 && <SectionLabel>Dashboards</SectionLabel>}
            {dashboards.map((item) => (
                <NavLink key={item.key} item={item} url={url} home={home} />
            ))}
            {resources.length > 0 && <SectionLabel>Resources</SectionLabel>}
            {blocksOf(resources).map((block) => {
                if (block.group === null) {
                    return block.items.map((item) => <NavLink key={item.key} item={item} url={url} home={home} />);
                }
                const group = block.group;
                const open = !collapsed.includes(group);

                return (
                    <div key={group} className="grid gap-0.5">
                        <button
                            type="button"
                            aria-expanded={open}
                            onClick={() => toggle(group)}
                            className="flex items-center justify-between rounded-md px-2.5 py-1.5 text-xs font-medium text-muted-foreground hover:text-foreground"
                        >
                            {group}
                            <ChevronDown
                                aria-hidden="true"
                                className={open
                                    ? 'size-3.5 transition-transform'
                                    : 'size-3.5 -rotate-90 transition-transform'}
                            />
                        </button>
                        {open && block.items.map((item) => <NavLink key={item.key} item={item} url={url} home={home} />)}
                    </div>
                );
            })}
        </nav>
    );
}
