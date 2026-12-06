import { router } from '@inertiajs/react';
import { type KeyboardEvent, useEffect, useRef, useState } from 'react';

import { Search } from 'lucide-react';

import { Input } from '@/components/ui/input';

type SearchResult = { id: number; title: string; href: string };

type SearchGroup = { resource: { key: string; label: string }; results: SearchResult[] };

const MINIMUM = 2;
const PAUSE = 150;

export function GlobalSearch({ panelPath }: { panelPath: string }) {
    const [query, setQuery] = useState('');
    const [groups, setGroups] = useState<SearchGroup[]>([]);
    const [open, setOpen] = useState(false);
    const [active, setActive] = useState(-1);
    const box = useRef<HTMLInputElement>(null);
    const results = groups.flatMap((group) => group.results);

    useEffect(() => {
        function focus(event: globalThis.KeyboardEvent) {
            const target = event.target as HTMLElement | null;
            const typing = target?.closest('input, textarea, select, [contenteditable="true"]');
            if (event.key !== '/' || typing) {
                return;
            }
            event.preventDefault();
            box.current?.focus();
        }
        window.addEventListener('keydown', focus);

        return () => window.removeEventListener('keydown', focus);
    }, []);

    useEffect(() => {
        const term = query.trim();
        if (term.length < MINIMUM) {
            setGroups([]);
            setOpen(false);
            return;
        }
        let current = true;
        const timer = window.setTimeout(() => {
            fetch(`${panelPath}/search?q=${encodeURIComponent(term)}`, { headers: { Accept: 'application/json' } })
                .then((response) => response.json())
                .then((answer: { groups: SearchGroup[] }) => {
                    if (!current) {
                        return;
                    }
                    setGroups(answer.groups);
                    setActive(-1);
                    setOpen(true);
                })
                .catch(() => setGroups([]));
        }, PAUSE);

        return () => {
            current = false;
            window.clearTimeout(timer);
        };
    }, [query, panelPath]);

    function visit(result: SearchResult) {
        setOpen(false);
        setQuery('');
        router.visit(result.href, {});
    }

    function keys(event: KeyboardEvent<HTMLInputElement>) {
        if (event.key === 'Escape') {
            setOpen(false);
            return;
        }
        if (!open || results.length === 0) {
            return;
        }
        if (event.key === 'ArrowDown') {
            event.preventDefault();
            setActive((index) => Math.min(index + 1, results.length - 1));
            return;
        }
        if (event.key === 'ArrowUp') {
            event.preventDefault();
            setActive((index) => Math.max(index - 1, 0));
            return;
        }
        if (event.key === 'Enter' && active >= 0) {
            event.preventDefault();
            visit(results[active]);
        }
    }

    let position = -1;

    return (
        <div className="relative">
            <Search aria-hidden="true" className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
            <Input
                ref={box}
                role="combobox"
                aria-label="Search everything"
                aria-expanded={open}
                aria-controls="global-search-results"
                aria-activedescendant={active >= 0
                    ? `global-search-${active}`
                    : undefined}
                placeholder="Search everything…"
                className="h-8 bg-muted/60 pr-8 pl-8 text-[13px]"
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                onKeyDown={keys}
                onBlur={() => window.setTimeout(() => setOpen(false), 150)}
            />
            <kbd aria-hidden="true" className="pointer-events-none absolute top-1/2 right-2 -translate-y-1/2 rounded-sm border bg-background px-1.5 text-[11px] text-muted-foreground">/</kbd>
            {open && (
                <div id="global-search-results" role="listbox" className="absolute z-50 mt-1 w-80 rounded-md border bg-popover p-2 text-sm shadow-md">
                    {groups.length === 0 && <p className="px-2 py-1 text-muted-foreground">No results</p>}
                    {groups.map((group) => (
                        <div key={group.resource.key} role="group" aria-label={group.resource.label} className="mb-2 last:mb-0">
                            <p className="px-2 py-1 text-xs font-medium text-muted-foreground">{group.resource.label}</p>
                            {group.results.map((result) => {
                                position += 1;
                                const index = position;

                                return (
                                    <div
                                        key={result.href}
                                        id={`global-search-${index}`}
                                        role="option"
                                        aria-selected={index === active}
                                        className={index === active
                                            ? 'cursor-pointer rounded bg-muted px-2 py-1'
                                            : 'cursor-pointer rounded px-2 py-1 hover:bg-muted'}
                                        onMouseDown={(event) => event.preventDefault()}
                                        onClick={() => visit(result)}
                                    >
                                        {result.title}
                                    </div>
                                );
                            })}
                        </div>
                    ))}
                </div>
            )}
        </div>
    );
}
