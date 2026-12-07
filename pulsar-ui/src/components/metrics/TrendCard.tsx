import type { TrendMetric } from '@/protocol';

import { MetricCard } from './MetricCard';

const WIDTH = 300;
const HEIGHT = 80;

function chartPoints(values: number[]): string {
    const highest = Math.max(1, ...values);
    const step = values.length > 1
        ? WIDTH / (values.length - 1)
        : 0;

    return values
        .map((value, index) => `${(index * step).toFixed(1)},${(HEIGHT - (value / highest) * HEIGHT).toFixed(1)}`)
        .join(' ');
}

export function TrendCard({ storageKey, metric, onRange }: { storageKey: string; metric: TrendMetric; onRange: (days: number) => void }) {
    const first = metric.points[0]?.date;
    const last = metric.points[metric.points.length - 1]?.date;

    return (
        <MetricCard storageKey={storageKey} label={metric.label} range={metric.range} ranges={metric.ranges} onRange={onRange}>
            <div className="flex items-end gap-4">
            <span className="text-2xl font-semibold tabular-nums">{metric.total.toLocaleString()}</span>
            <svg
                role="img"
                aria-label={`${metric.label}, ${metric.points.length} days`}
                viewBox={`0 -4 ${WIDTH} ${HEIGHT + 8}`}
                preserveAspectRatio="none"
                className="h-9 min-w-0 flex-1 text-primary"
            >
                <title>{metric.points.map((point) => `${point.date}: ${point.value}`).join(', ')}</title>
                <polyline
                    points={chartPoints(metric.points.map((point) => point.value))}
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="2"
                    vectorEffect="non-scaling-stroke"
                />
            </svg>
            </div>
            <div className="flex justify-between text-[11px] text-muted-foreground">
                <span>{first}</span>
                <span>{last}</span>
            </div>
        </MetricCard>
    );
}
