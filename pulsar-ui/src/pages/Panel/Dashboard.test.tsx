import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import type { DashboardProps, Metric } from '@/protocol';
import { example, renderPage } from '@/test/renderPage';

import Dashboard from './Dashboard';

afterEach(() => {
    vi.restoreAllMocks();
    window.localStorage.clear();
});

test('the sidebar links to each resource and names the panel', () => {
    renderPage('Panel/Dashboard', Dashboard, example<DashboardProps>('Panel/Dashboard'));

    expect(screen.getByRole('link', { name: 'Cars' })).toHaveAttribute('href', '/admin/resources/cars');
    expect(screen.getAllByText('Admin').length).toBeGreaterThan(0);
    expect(screen.getByText('Ada Admin')).toBeInTheDocument();
});

test('a flashed toast is shown', async () => {
    renderPage('Panel/Dashboard', Dashboard, example<DashboardProps>('Panel/Dashboard'), { toast: 'Car deleted.' });

    expect(await screen.findByText('Car deleted.')).toBeInTheDocument();
});

test('signing out posts to the panel logout route', async () => {
    const { visits } = renderPage('Panel/Dashboard', Dashboard, example<DashboardProps>('Panel/Dashboard'));

    await userEvent.click(screen.getByRole('button', { name: 'Account' }));
    await userEvent.click(screen.getByRole('button', { name: 'Sign out' }));

    expect(visits).toHaveBeenCalledWith('/admin/logout', expect.objectContaining({ method: 'post' }));
});

function fleet(change: Partial<DashboardProps> = {}): DashboardProps {
    return { ...example<DashboardProps>('Panel/Dashboard'), ...change };
}

function valueMetric(value: number, previous: number | null): Metric {
    return {
        key: 'completed',
        label: 'Completed reservations',
        kind: 'value',
        value,
        previous,
        range: previous === null ? null : 7,
        ranges: previous === null ? [] : [{ value: 7, label: 'Last 7 days' }, { value: 30, label: 'Last 30 days' }],
    };
}

test('the dashboard is titled and shows a card for each metric', () => {
    renderPage('Panel/Dashboard', Dashboard, fleet());

    expect(screen.getByRole('heading', { name: 'Fleet overview' })).toBeInTheDocument();
    for (const label of ['Completed reservations', 'Reservations per day', 'Cars by status', 'Utilization per location']) {
        expect(screen.getByRole('region', { name: label })).toBeInTheDocument();
    }
});

test('a value card shows the number and the change against the previous period', () => {
    renderPage('Panel/Dashboard', Dashboard, fleet({ metrics: [valueMetric(3, 2)] }));

    const card = screen.getByRole('region', { name: 'Completed reservations' });
    expect(within(card).getByText('3')).toBeInTheDocument();
    expect(within(card).getByText('+50%')).toBeInTheDocument();
});

test('a value card shows a dash when the previous period had none', () => {
    renderPage('Panel/Dashboard', Dashboard, fleet({ metrics: [valueMetric(4, 0)] }));

    expect(within(screen.getByRole('region', { name: 'Completed reservations' })).getByText('—')).toBeInTheDocument();
});

test('a value card without ranges shows no change and no picker', () => {
    renderPage('Panel/Dashboard', Dashboard, fleet({ metrics: [valueMetric(5, null)] }));

    const card = screen.getByRole('region', { name: 'Completed reservations' });
    expect(within(card).getByText('5')).toBeInTheDocument();
    expect(within(card).queryByRole('combobox')).not.toBeInTheDocument();
    expect(within(card).queryByText('—')).not.toBeInTheDocument();
});

test('a trend card draws one point per day and shows the total', () => {
    renderPage('Panel/Dashboard', Dashboard, fleet());

    const card = screen.getByRole('region', { name: 'Reservations per day' });
    const chart = within(card).getByRole('img', { name: 'Reservations per day, 7 days' });
    expect(chart.querySelector('polyline')?.getAttribute('points')?.trim().split(/\s+/)).toHaveLength(7);
    expect(within(card).getByText('9')).toBeInTheDocument();
});

test('a partition card lists each slice with its count', () => {
    renderPage('Panel/Dashboard', Dashboard, fleet());

    const card = screen.getByRole('region', { name: 'Cars by status' });
    expect(within(card).getByText('Available')).toBeInTheDocument();
    expect(within(card).getByText('9')).toBeInTheDocument();
    expect(within(card).getByText('Maintenance')).toBeInTheDocument();
});

test('a progress card shows each bar as value out of target', () => {
    renderPage('Panel/Dashboard', Dashboard, fleet());

    const card = screen.getByRole('region', { name: 'Utilization per location' });
    expect(within(card).getByText('Acme Midway Lot')).toBeInTheDocument();
    expect(within(card).getAllByText('1 / 2')).toHaveLength(2);
});

test('changing a range reloads only the metrics and keeps the other ranges', async () => {
    const { visits } = renderPage('Panel/Dashboard', Dashboard, fleet());

    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Range for Completed reservations' }), '30');

    expect(visits).toHaveBeenCalledWith(
        '/admin?range_completed=30&range_reservations-per-day=7',
        expect.objectContaining({ only: ['metrics'], preserveState: true, preserveScroll: true }),
    );
});

test('tabs show only when there are two or more dashboards', () => {
    const { unmount } = renderPage('Panel/Dashboard', Dashboard, fleet());
    expect(screen.queryByRole('navigation', { name: 'Dashboards' })).not.toBeInTheDocument();
    unmount();

    renderPage(
        'Panel/Dashboard',
        Dashboard,
        fleet({
            dashboards: [
                { key: 'fleet', label: 'Fleet overview', href: '/admin/dashboards/fleet' },
                { key: 'money', label: 'Revenue', href: '/admin/dashboards/money' },
            ],
        }),
    );

    const tabs = screen.getByRole('navigation', { name: 'Dashboards' });
    expect(within(tabs).getByRole('link', { name: 'Fleet overview' })).toHaveAttribute('aria-current', 'page');
    expect(within(tabs).getByRole('link', { name: 'Revenue' })).toHaveAttribute('href', '/admin/dashboards/money');
});

test('a dashboard with nothing visible says so', () => {
    renderPage('Panel/Dashboard', Dashboard, fleet({ metrics: [] }));

    expect(screen.getByText('There is nothing here for you yet.')).toBeInTheDocument();
});

test('a panel without dashboards points at the sidebar', () => {
    renderPage('Panel/Dashboard', Dashboard, fleet({ dashboard: null, dashboards: [], metrics: [] }));

    expect(screen.getByText('Choose a resource from the sidebar.')).toBeInTheDocument();
});

test('a metric card collapses, and the dashboard remembers it', async () => {
    const props = example<DashboardProps>('Panel/Dashboard');
    const [metric] = props.metrics;
    const { unmount } = renderPage('Panel/Dashboard', Dashboard, props);
    const card = screen.getByRole('region', { name: metric.label });

    await userEvent.click(within(card).getByRole('button', { name: metric.label }));

    expect(within(card).getByRole('button', { name: metric.label })).toHaveAttribute('aria-expanded', 'false');
    expect(window.localStorage.getItem(`pulsar:metric:${props.dashboard?.key}:${metric.key}`)).toBe('closed');

    unmount();
    renderPage('Panel/Dashboard', Dashboard, props);

    expect(screen.getByRole('button', { name: metric.label })).toHaveAttribute('aria-expanded', 'false');
});
