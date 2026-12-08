import { Link } from '@inertiajs/react';
import { Fragment, useLayoutEffect, useRef, useState } from 'react';

import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { cn } from '@/lib/utils';
import type { Breadcrumb } from '@/protocol';

function Separator({ className }: { className?: string }) {
    return <span aria-hidden="true" className={cn('shrink-0 text-border', className)}>/</span>;
}

function Crumb({ item, current }: { item: Breadcrumb; current: boolean }) {
    if (item.href === null) {
        return (
            <span
                aria-current={current
                    ? 'page'
                    : undefined}
                className="min-w-8 truncate text-muted-foreground"
            >
                {item.label}
            </span>
        );
    }

    return (
        <Link href={item.href} className="max-w-40 min-w-8 shrink-0 truncate text-muted-foreground hover:text-foreground">
            {item.label}
        </Link>
    );
}

function CollapsedPath({ items }: { items: Breadcrumb[] }) {
    const [open, setOpen] = useState(false);

    return (
        <Popover open={open} onOpenChange={setOpen}>
            <PopoverTrigger asChild>
                <button
                    type="button"
                    aria-label="Show path"
                    title="Show path"
                    className="h-6 shrink-0 rounded-sm px-1 text-muted-foreground outline-none hover:bg-muted hover:text-foreground focus-visible:ring-1 focus-visible:ring-ring"
                >
                    …
                </button>
            </PopoverTrigger>
            <PopoverContent align="start" className="w-56 rounded-md p-1">
                <ul aria-label="Path" className="grid">
                    {items.map((item, position) => (
                        <li key={position}>
                            {item.href === null
                                ? <span className="block truncate px-2.5 py-1.5 text-[13px] text-muted-foreground">{item.label}</span>
                                : (
                                    <Link
                                        href={item.href}
                                        onClick={() => setOpen(false)}
                                        className="block truncate rounded-sm px-2.5 py-1.5 text-[13px] outline-none hover:bg-muted focus-visible:bg-muted"
                                    >
                                        {item.label}
                                    </Link>
                                )}
                        </li>
                    ))}
                </ul>
            </PopoverContent>
        </Popover>
    );
}

function Trail({ items, folded }: { items: Breadcrumb[]; folded: boolean }) {
    const last = items.length - 1;
    const middle = items.slice(1, -1);

    return items.map((item, position) => {
        if (folded && position > 0 && position < last) {
            return position === 1
                ? (
                    <Fragment key={position}>
                        <Separator />
                        <CollapsedPath items={middle} />
                    </Fragment>
                )
                : null;
        }

        return (
            <Fragment key={position}>
                {position > 0 && <Separator />}
                <Crumb item={item} current={position === last} />
            </Fragment>
        );
    });
}

/**
 * The trail shows every crumb while it fits. When it doesn't, the middle crumbs fold into "…", which opens them as a
 * menu. The width of the whole trail is remembered from the last time it was shown, so it unfolds again as soon as the
 * header has that much room.
 */
export function Breadcrumbs({ items }: { items: Breadcrumb[] }) {
    const box = useRef<HTMLDivElement>(null);
    const whole = useRef(0);
    const [tight, setTight] = useState(false);

    useLayoutEffect(() => {
        setTight(false);
    }, [items]);

    useLayoutEffect(() => {
        const outer = box.current;
        if (!outer) {
            return;
        }
        const measure = () => {
            if (!tight) {
                whole.current = outer.scrollWidth;
                if (outer.scrollWidth > outer.clientWidth) {
                    setTight(true);
                }
            } else if (outer.clientWidth >= whole.current) {
                setTight(false);
            }
        };
        measure();
        if (typeof ResizeObserver === 'undefined') {
            return;
        }
        const observer = new ResizeObserver(measure);
        observer.observe(outer);

        return () => observer.disconnect();
    }, [items, tight]);

    return (
        <div ref={box} className="flex min-w-0 flex-1 items-center gap-1.5 overflow-hidden">
            <Trail items={items} folded={tight && items.length > 2} />
        </div>
    );
}
