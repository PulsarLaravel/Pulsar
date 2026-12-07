import type { PartitionMetric } from '@/protocol';

import { MetricCard } from './MetricCard';

export function PartitionCard({ storageKey, metric }: { storageKey: string; metric: PartitionMetric }) {
    const total = metric.slices.reduce((sum, slice) => sum + slice.count, 0);

    return (
        <MetricCard storageKey={storageKey} label={metric.label}>
            {metric.slices.length === 0 && <p className="text-sm text-muted-foreground">No records.</p>}
            <ul className="flex flex-col gap-2">
                {metric.slices.map((slice) => (
                    <li key={String(slice.value)} className="flex flex-col gap-1">
                        <div className="flex justify-between text-sm">
                            <span>{slice.label}</span>
                            <span className="tabular-nums text-muted-foreground">{slice.count}</span>
                        </div>
                        <div className="h-1.5 rounded-[2px] bg-muted">
                            <div
                                className="h-1.5 rounded-[2px] bg-primary"
                                style={{ width: `${(slice.count / Math.max(total, 1)) * 100}%` }}
                            />
                        </div>
                    </li>
                ))}
            </ul>
        </MetricCard>
    );
}
