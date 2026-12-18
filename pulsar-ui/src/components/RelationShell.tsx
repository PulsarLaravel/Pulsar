import { router } from '@inertiajs/react';
import { ChevronRight } from 'lucide-react';
import { type ReactNode, useEffect, useId, useRef, useState } from 'react';

import { cn, formatCount } from '@/lib/utils';

export function storedValue(key: string) {
    return window.localStorage.getItem(key);
}

export function useStoredOpen(key: string, startOpen: boolean): [boolean, () => void] {
    const [open, setOpen] = useState(() => {
        const stored = storedValue(key);
        if (stored === null) {
            return startOpen;
        }

        return stored === 'open';
    });

    function toggle() {
        const next = !open;
        setOpen(next);
        window.localStorage.setItem(key, next
            ? 'open'
            : 'closed');
    }

    return [open, toggle];
}

type RelationShellProps = {
    storageKey: string;
    label: string;
    startOpen: boolean;
    count?: number;
    lazyProp: string | null;
    header?: ReactNode;
    toolbar?: ReactNode;
    regionLabel?: string;
    className?: string;
    children: ReactNode;
};

export function RelationShell({ storageKey, label, startOpen, count, lazyProp, header, toolbar, regionLabel, className, children }: RelationShellProps) {
    const headingId = useId();
    const bodyId = useId();
    const [open, toggle] = useStoredOpen(storageKey, startOpen);
    const requested = useRef<string | null>(null);

    useEffect(() => {
        if (!open || lazyProp === null || requested.current === lazyProp) {
            return;
        }
        requested.current = lazyProp;
        router.reload({
            only: [lazyProp],
            onFinish: () => {
                requested.current = null;
            },
        });
    }, [open, lazyProp]);

    return (
        <section
            aria-labelledby={regionLabel === undefined
                ? headingId
                : undefined}
            aria-label={regionLabel}
            className={cn('mt-4 rounded-lg border', className)}
        >
            <div className={cn('flex min-h-10 flex-wrap items-center gap-3 rounded-t-lg bg-muted/40 px-4 py-1.5', open
                ? 'border-b'
                : 'rounded-b-lg')}>
                <button
                    type="button"
                    aria-expanded={open}
                    aria-controls={bodyId}
                    onClick={toggle}
                    className="-ml-2 flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[13px] font-medium hover:bg-muted"
                >
                    <ChevronRight aria-hidden="true" className={cn('size-3.5 text-muted-foreground transition-transform', open && 'rotate-90')} />
                    <span id={headingId}>{label}</span>
                </button>
                {count !== undefined && <span className="-ml-1.5 text-[13px] text-muted-foreground">{formatCount(count)}</span>}
                {open && header}
                {open && toolbar && <div className="ml-auto flex items-center gap-2">{toolbar}</div>}
            </div>
            {open && <div id={bodyId}>{children}</div>}
        </section>
    );
}

export function RelationLoading({ label }: { label: string }) {
    return <div role="status" aria-label={`Loading ${label.toLowerCase()}`} className="h-28 animate-pulse bg-muted/20" />;
}
