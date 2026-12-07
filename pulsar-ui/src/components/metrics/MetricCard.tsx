import { ChevronRight } from 'lucide-react';
import { type ReactNode, useId } from 'react';

import { useStoredOpen } from '@/components/RelationShell';
import { NativeSelect } from '@/components/ui/native-select';
import { cn } from '@/lib/utils';
import type { MetricRanges } from '@/protocol';

type Props = {
    storageKey: string;
    label: string;
    range?: number | null;
    ranges?: MetricRanges;
    onRange?: (days: number) => void;
    children: ReactNode;
};

export function MetricCard({ storageKey, label, range = null, ranges = [], onRange, children }: Props) {
    const headingId = useId();
    const bodyId = useId();
    const [open, toggle] = useStoredOpen(storageKey, true);

    return (
        <section
            aria-labelledby={headingId}
            className="flex flex-col gap-3 rounded-lg border bg-card p-4 text-card-foreground"
        >
            <div className="flex items-start justify-between gap-3">
                <h2 className="text-sm font-medium text-muted-foreground">
                    <button
                        type="button"
                        aria-expanded={open}
                        aria-controls={bodyId}
                        onClick={toggle}
                        className="-my-0.5 -ml-1.5 flex items-center gap-1 rounded-md px-1 py-0.5 hover:bg-muted hover:text-foreground"
                    >
                        <ChevronRight aria-hidden="true" className={cn('size-3.5 transition-transform', open && 'rotate-90')} />
                        <span id={headingId}>{label}</span>
                    </button>
                </h2>
                {open && ranges.length > 0 && range !== null && (
                    <NativeSelect
                        aria-label={`Range for ${label}`}
                        className="-my-1 h-7 w-auto [field-sizing:content] border-0 bg-transparent pr-6 pl-1 text-xs text-muted-foreground shadow-none hover:text-foreground"
                        value={String(range)}
                        onChange={(event) => onRange?.(Number(event.currentTarget.value))}
                    >
                        {ranges.map((option) => (
                            <option key={option.value} value={option.value}>
                                {option.label}
                            </option>
                        ))}
                    </NativeSelect>
                )}
            </div>
            {open && <div id={bodyId} className="flex flex-col gap-3">{children}</div>}
        </section>
    );
}
