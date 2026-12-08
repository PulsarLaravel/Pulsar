import { Link } from '@inertiajs/react';
import { Fragment, useState } from 'react';

import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { cn } from '@/lib/utils';
import type { Breadcrumb } from '@/protocol';

function Separator({ className }: { className?: string }) {
    return <span aria-hidden="true" className={cn('shrink-0 text-border', className)}>/</span>;
}

function Crumb({ item, current, className }: { item: Breadcrumb; current: boolean; className?: string }) {
    if (item.href === null) {
        return (
            <span
                aria-current={current
                    ? 'page'
                    : undefined}
                className={cn('min-w-8 truncate text-muted-foreground', className)}
            >
                {item.label}
            </span>
        );
    }

    return (
        <Link href={item.href} className={cn('max-w-40 min-w-8 shrink-0 truncate text-muted-foreground hover:text-foreground', className)}>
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
                    className="h-6 shrink-0 rounded-sm px-1 text-muted-foreground outline-none hover:bg-muted hover:text-foreground focus-visible:ring-1 focus-visible:ring-ring 2xl:hidden"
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

export function Breadcrumbs({ items }: { items: Breadcrumb[] }) {
    const last = items.length - 1;
    const middle = items.slice(1, -1);

    return items.map((item, position) => {
        const inMiddle = position > 0 && position < last;
        const wideOnly = inMiddle
            ? 'hidden 2xl:inline'
            : undefined;

        return (
            <Fragment key={position}>
                {position === 1 && middle.length > 0 && (
                    <>
                        <Separator className="2xl:hidden" />
                        <CollapsedPath items={middle} />
                    </>
                )}
                {position > 0 && <Separator className={wideOnly} />}
                <Crumb item={item} current={position === last} className={wideOnly} />
            </Fragment>
        );
    });
}
