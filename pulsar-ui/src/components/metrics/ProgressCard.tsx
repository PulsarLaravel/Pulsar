import type { ProgressMetric } from '@/protocol';

import { MetricCard } from './MetricCard';

export function ProgressCard({ storageKey, metric }: { storageKey: string; metric: ProgressMetric }) {
    return (
        <MetricCard storageKey={storageKey} label={metric.label}>
            {metric.bars.length === 0 && <p className="text-sm text-muted-foreground">No records.</p>}
            <ul className="flex flex-col gap-3">
                {metric.bars.map((bar) => (
                    <li key={bar.label} className="flex flex-col gap-1">
                        <div className="flex justify-between text-sm">
                            <span>{bar.label}</span>
                            <span className="tabular-nums text-muted-foreground">{`${bar.value} / ${bar.target}`}</span>
                        </div>
                        <div
                            role="progressbar"
                            aria-label={bar.label}
                            aria-valuenow={bar.value}
                            aria-valuemin={0}
                            aria-valuemax={bar.target}
                            className="h-1.5 rounded-[2px] bg-muted"
                        >
                            <div
                                className="h-1.5 rounded-[2px] bg-primary"
                                style={{ width: `${Math.min(100, (bar.value / Math.max(bar.target, 1)) * 100)}%` }}
                            />
                        </div>
                    </li>
                ))}
            </ul>
        </MetricCard>
    );
}
