import { Link } from '@inertiajs/react';
import { Fragment } from 'react';

import { cn } from '@/lib/utils';
import type { Breadcrumb } from '@/protocol';

function Separator({ className }: { className?: string }) {
    return <span aria-hidden="true" className={cn('shrink-0 text-border', className)}>/</span>;
}

export function Breadcrumbs({ items }: { items: Breadcrumb[] }) {
    const last = items.length - 1;

    return items.map((item, position) => {
        const middle = position > 0 && position < last;
        const narrowOnly = middle
            ? 'hidden 2xl:inline'
            : undefined;
        const collapsed = position === 1 && last > 1 && (
            <>
                <Separator className="2xl:hidden" />
                <span aria-hidden="true" className="shrink-0 text-muted-foreground 2xl:hidden">…</span>
            </>
        );
        const separator = position > 0 && <Separator className={narrowOnly} />;
        if (item.href === null) {
            return (
                <Fragment key={position}>
                    {collapsed}
                    {separator}
                    <span
                        aria-current={position === last
                            ? 'page'
                            : undefined}
                        className={cn('min-w-8 truncate text-muted-foreground', narrowOnly)}
                    >
                        {item.label}
                    </span>
                </Fragment>
            );
        }

        return (
            <Fragment key={position}>
                {collapsed}
                {separator}
                <Link href={item.href} className={cn('max-w-40 min-w-8 shrink-0 truncate text-muted-foreground hover:text-foreground', narrowOnly)}>
                    {item.label}
                </Link>
            </Fragment>
        );
    });
}
