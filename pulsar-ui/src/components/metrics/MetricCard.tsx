import { type ReactNode, useId } from 'react';

import { NativeSelect } from '@/components/ui/native-select';
import type { MetricRanges } from '@/protocol';

type Props = {
    label: string;
    range?: number | null;
    ranges?: MetricRanges;
    onRange?: (days: number) => void;
    children: ReactNode;
};

export function MetricCard({ label, range = null, ranges = [], onRange, children }: Props) {
    const headingId = useId();

    return (
        <section
            aria-labelledby={headingId}
            className="flex flex-col gap-4 rounded-xl border bg-card p-5 text-card-foreground shadow-sm"
        >
            <div className="flex items-start justify-between gap-3">
                <h2 id={headingId} className="text-sm font-medium text-muted-foreground">
                    {label}
                </h2>
                {ranges.length > 0 && range !== null && (
                    <NativeSelect
                        aria-label={`Range for ${label}`}
                        className="h-8 w-auto text-xs"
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
            {children}
        </section>
    );
}
