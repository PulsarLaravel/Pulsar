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
                ? 'grid size-4 shrink-0 place-items-center rounded-sm border border-primary text-[9px] font-bold text-primary'
                : 'grid size-4 shrink-0 place-items-center rounded-sm border text-[9px] font-bold text-muted-foreground'}
        >
            {item.label.slice(0, 1).toUpperCase()}
        </span>
    );
}

function NavLink({ item, url, home, collapsed }: { item: NavigationItem; url: string; home: string; collapsed: boolean }) {
    const active = current(url, item.href, home);
    const spacing = collapsed
        ? 'justify-center px-0 py-2'
        : 'py-1.5 pr-4 pl-[18px]';

    return (
        <Link
            href={item.href}
            title={collapsed
                ? item.label
                : undefined}
            aria-current={active
                ? 'page'
                : undefined}
            className={active
                ? `group flex items-center gap-2.5 border-l-2 border-primary text-[13px] font-semibold text-foreground ${spacing}`
                : `group flex items-center gap-2.5 border-l-2 border-transparent text-[13px] text-sidebar-foreground transition-colors hover:text-foreground ${spacing}`}
        >
            <NavIcon item={item} active={active} />
            <span className={collapsed
                ? 'sr-only'
                : undefined}>{item.label}</span>
        </Link>
    );
}

function SectionLabel({ children }: { children: string }) {
    return <p className="px-5 pt-5 pb-1 text-[11px] font-medium text-muted-foreground first:pt-1">{children}</p>;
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

export function SidebarNav({ items, url, home, collapsed = false }: { items: NavigationItem[]; url: string; home: string; collapsed?: boolean }) {
    const [closedGroups, setClosedGroups] = useState<string[]>(storedCollapsed);
    const dashboards = items.filter((item) => item.section === 'dashboards');
    const resources = items.filter((item) => item.section === 'resources');
    const admin = items.filter((item) => item.section === 'admin');

    function toggle(group: string) {
        const next = closedGroups.includes(group)
            ? closedGroups.filter((name) => name !== group)
            : [...closedGroups, group];
        setClosedGroups(next);
        window.localStorage.setItem(collapsedKey, JSON.stringify(next));
    }

    return (
        <nav aria-label="Main" className="flex flex-1 flex-col overflow-y-auto pb-6">
            {dashboards.length > 0 && !collapsed && <SectionLabel>Dashboards</SectionLabel>}
            {dashboards.map((item) => (
                <NavLink key={item.key} item={item} url={url} home={home} collapsed={collapsed} />
            ))}
            {resources.length > 0 && !collapsed && <SectionLabel>Resources</SectionLabel>}
            {collapsed && resources.length > 0 && <hr aria-hidden="true" className="mx-3 my-2" />}
            {blocksOf(resources).map((block) => {
                if (block.group === null || collapsed) {
                    return block.items.map((item) => <NavLink key={item.key} item={item} url={url} home={home} collapsed={collapsed} />);
                }
                const group = block.group;
                const open = !closedGroups.includes(group);

                return (
                    <div key={group} className="grid">
                        <button
                            type="button"
                            aria-expanded={open}
                            onClick={() => toggle(group)}
                            className="flex items-center justify-between px-5 pt-3 pb-1 text-[11px] font-medium text-muted-foreground hover:text-foreground"
                        >
                            {group}
                            <ChevronDown
                                aria-hidden="true"
                                className={open
                                    ? 'size-3.5 transition-transform'
                                    : 'size-3.5 -rotate-90 transition-transform'}
                            />
                        </button>
                        {open && block.items.map((item) => <NavLink key={item.key} item={item} url={url} home={home} collapsed={false} />)}
                    </div>
                );
            })}
            {admin.length > 0 && !collapsed && <SectionLabel>Admin</SectionLabel>}
            {collapsed && admin.length > 0 && <hr aria-hidden="true" className="mx-3 my-2" />}
            {admin.map((item) => (
                <NavLink key={item.key} item={item} url={url} home={home} collapsed={collapsed} />
            ))}
        </nav>
    );
}
