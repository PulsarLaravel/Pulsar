import type { ValueMetric } from '@/protocol';

import { MetricCard } from './MetricCard';

export function change(value: number, previous: number): string {
    if (previous === 0) {
        return '—';
    }
    const percent = Math.round(((value - previous) / previous) * 100);

    return percent > 0
        ? `+${percent}%`
        : `${percent}%`;
}

export function ValueCard({ storageKey, metric, onRange }: { storageKey: string; metric: ValueMetric; onRange: (days: number) => void }) {
    return (
        <MetricCard storageKey={storageKey} label={metric.label} range={metric.range} ranges={metric.ranges} onRange={onRange}>
            <div className="flex items-baseline gap-3">
                <span className="text-2xl font-semibold tabular-nums">{metric.value.toLocaleString()}</span>
                {metric.previous !== null && (
                    <span className="text-sm text-muted-foreground" title={`Previous period: ${metric.previous}`}>
                        {change(metric.value, metric.previous)}
                    </span>
                )}
            </div>
        </MetricCard>
    );
}
