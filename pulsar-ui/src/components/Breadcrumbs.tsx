import { Link } from '@inertiajs/react';
import { Fragment } from 'react';

import type { Breadcrumb } from '@/protocol';

export function Breadcrumbs({ items }: { items: Breadcrumb[] }) {
    return items.map((item, position) => {
        const separator = position > 0 && <span aria-hidden="true" className="text-border">/</span>;
        if (item.href === null) {
            return (
                <Fragment key={position}>
                    {separator}
                    <span aria-current={position === items.length - 1
                        ? 'page'
                        : undefined} className="truncate text-muted-foreground">{item.label}</span>
                </Fragment>
            );
        }

        return (
            <Fragment key={position}>
                {separator}
                <Link href={item.href} className="shrink-0 truncate text-muted-foreground hover:text-foreground">
                    {item.label}
                </Link>
            </Fragment>
        );
    });
}
