import { Link, router, usePage } from '@inertiajs/react';

import { PartitionCard } from '@/components/metrics/PartitionCard';
import { ProgressCard } from '@/components/metrics/ProgressCard';
import { TrendCard } from '@/components/metrics/TrendCard';
import { ValueCard } from '@/components/metrics/ValueCard';
import PanelLayout from '@/layouts/PanelLayout';
import { cn } from '@/lib/utils';
import type { DashboardProps, Metric } from '@/protocol';

function rangeUrl(url: string, metrics: Metric[], key: string, days: number): string {
    const params = new URLSearchParams();
    for (const metric of metrics) {
        if ((metric.kind === 'value' || metric.kind === 'trend') && metric.range !== null) {
            params.set(`range_${metric.key}`, String(metric.key === key ? days : metric.range));
        }
    }

    return `${url.split('?')[0]}?${params.toString()}`;
}

export default function Dashboard({ navigation, dashboard, dashboards, metrics }: DashboardProps) {
    const { url } = usePage();

    function pickRange(key: string, days: number) {
        router.visit(rangeUrl(url, metrics, key, days), {
            only: ['metrics'],
            preserveState: true,
            preserveScroll: true,
        });
    }

    if (dashboard === null) {
        return (
            <PanelLayout title="Dashboard">
                <p className="text-muted-foreground">
                    {navigation.length > 0
                        ? 'Choose a resource from the sidebar.'
                        : 'There is nothing here for you yet.'}
                </p>
            </PanelLayout>
        );
    }

    const cardKey = (metric: Metric) => `pulsar:metric:${dashboard.key}:${metric.key}`;
    const headline = metrics.filter((metric) => metric.kind === 'value' || metric.kind === 'trend');
    const lists = metrics.filter((metric) => metric.kind === 'partition' || metric.kind === 'progress');

    return (
        <PanelLayout title={dashboard.label}>
            {dashboards.length > 1 && (
                <nav aria-label="Dashboards" className="mb-6 flex gap-1 border-b">
                    {dashboards.map((link) => (
                        <Link
                            key={link.key}
                            href={link.href}
                            aria-current={link.key === dashboard.key
                                ? 'page'
                                : undefined}
                            className={cn(
                                '-mb-px border-b-2 px-3 py-2 text-sm',
                                link.key === dashboard.key
                                    ? 'border-primary font-medium'
                                    : 'border-transparent text-muted-foreground hover:text-foreground',
                            )}
                        >
                            {link.label}
                        </Link>
                    ))}
                </nav>
            )}
            {metrics.length === 0 && <p className="text-muted-foreground">There is nothing here for you yet.</p>}
            {headline.length > 0 && (
                <div className="mb-3 grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
                    {headline.map((metric) => {
                        const onRange = (days: number) => pickRange(metric.key, days);
                        if (metric.kind === 'trend') {
                            return <TrendCard key={metric.key} storageKey={cardKey(metric)} metric={metric} onRange={onRange} />;
                        }

                        return metric.kind === 'value' && <ValueCard key={metric.key} storageKey={cardKey(metric)} metric={metric} onRange={onRange} />;
                    })}
                </div>
            )}
            {lists.length > 0 && (
                <div className="gap-3 sm:columns-2 xl:columns-3 [&>*]:mb-3 [&>*]:break-inside-avoid">
                    {lists.map((metric) => {
                        if (metric.kind === 'partition') {
                            return <PartitionCard key={metric.key} storageKey={cardKey(metric)} metric={metric} />;
                        }

                        return metric.kind === 'progress' && <ProgressCard key={metric.key} storageKey={cardKey(metric)} metric={metric} />;
                    })}
                </div>
            )}
        </PanelLayout>
    );
}
