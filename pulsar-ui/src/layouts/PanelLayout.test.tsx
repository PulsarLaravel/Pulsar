import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import Dashboard from '@/pages/Panel/Dashboard';
import type { DashboardProps, TeamContext } from '@/protocol';
import { example, renderPage } from '@/test/renderPage';

afterEach(() => vi.restoreAllMocks());

function dashboardIn(team: TeamContext | null) {
    return renderPage('Panel/Dashboard', Dashboard, { ...example<DashboardProps>('Panel/Dashboard'), team });
}

const acme = { id: '1', label: 'Acme Holdings' };
const globex = { id: '2', label: 'Globex Corporation' };

test('a panel without teams shows no switcher', () => {
    dashboardIn(null);

    expect(screen.queryByRole('button', { name: /^Team/ })).not.toBeInTheDocument();
    expect(screen.queryByText('Acme Holdings')).not.toBeInTheDocument();
});

test('one team shows its name in the sidebar without a menu', () => {
    dashboardIn({ current: acme, options: [acme] });

    const sidebar = screen.getByRole('complementary');
    expect(within(sidebar).getByText('Acme Holdings')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /^Team/ })).not.toBeInTheDocument();
});

test('the team picker lives in the sidebar, not the breadcrumb', () => {
    dashboardIn({ current: acme, options: [acme, globex] });

    expect(within(screen.getByRole('complementary')).getByRole('button', { name: 'Team: Acme Holdings' })).toBeInTheDocument();
    expect(within(screen.getByRole('navigation', { name: 'Breadcrumb' })).queryByText('Acme Holdings')).not.toBeInTheDocument();
});

test('choosing another team posts it', async () => {
    const { visits } = dashboardIn({ current: acme, options: [acme, globex] });

    await userEvent.click(screen.getByRole('button', { name: 'Team: Acme Holdings' }));
    const teams = await screen.findByRole('list', { name: 'Teams' });
    expect(within(teams).getByRole('button', { name: 'Acme Holdings' })).toHaveAttribute('aria-current', 'true');
    await userEvent.click(within(teams).getByRole('button', { name: 'Globex Corporation' }));

    expect(visits).toHaveBeenCalledWith('/admin/team', expect.objectContaining({ method: 'post', data: { team: '2' } }));
});

test('choosing the current team posts nothing', async () => {
    const { visits } = dashboardIn({ current: acme, options: [acme, globex] });

    await userEvent.click(screen.getByRole('button', { name: 'Team: Acme Holdings' }));
    await userEvent.click(within(await screen.findByRole('list', { name: 'Teams' })).getByRole('button', { name: 'Acme Holdings' }));

    expect(visits).not.toHaveBeenCalledWith('/admin/team', expect.anything());
});

test('a collapsed sidebar keeps the team picker as initials', () => {
    window.localStorage.setItem('panel.sidebar', 'collapsed');
    dashboardIn({ current: acme, options: [acme, globex] });

    const picker = screen.getByRole('button', { name: 'Team: Acme Holdings' });
    expect(picker).toHaveTextContent('AH');
    window.localStorage.removeItem('panel.sidebar');
});

test('a panel that does not describe its users still offers search and sign out', async () => {
    const { visits } = renderPage('Panel/Dashboard', Dashboard, { ...example<DashboardProps>('Panel/Dashboard'), auth: { user: null } });

    expect(screen.getByRole('combobox', { name: /search/i })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Account' }));
    await userEvent.click(screen.getByRole('button', { name: 'Sign out' }));

    expect(visits).toHaveBeenCalledWith('/admin/logout', expect.objectContaining({ method: 'post' }));
});

const navigation: DashboardProps['navigation'] = [
    { key: 'dashboard-fleet', label: 'Fleet overview', href: '/admin', section: 'dashboards', group: null, icon: 'layout-dashboard' },
    { key: 'cars', label: 'Cars', href: '/admin/resources/cars', section: 'resources', group: 'Fleet', icon: 'car' },
    { key: 'drivers', label: 'Drivers', href: '/admin/resources/drivers', section: 'resources', group: 'Fleet', icon: 'not-an-icon' },
    { key: 'roles', label: 'Roles', href: '/admin/resources/roles', section: 'admin', group: null, icon: 'shield' },
    { key: 'reports', label: 'Reports', href: '/admin/resources/reports', section: 'resources', group: 'Access', icon: null },
    { key: 'notes', label: 'Notes', href: '/admin/resources/notes', section: 'resources', group: null, icon: null },
];

function withNavigation() {
    return renderPage('Panel/Dashboard', Dashboard, { ...example<DashboardProps>('Panel/Dashboard'), navigation });
}

test('the sidebar lists dashboards, then resources under their groups', () => {
    withNavigation();

    const sidebar = screen.getByRole('navigation', { name: 'Main' });
    expect(within(sidebar).getByText('Dashboards')).toBeInTheDocument();
    expect(within(sidebar).getByText('Resources')).toBeInTheDocument();
    expect(within(sidebar).getByRole('button', { name: 'Fleet' })).toHaveAttribute('aria-expanded', 'true');
    expect(within(sidebar).getByRole('button', { name: 'Access' })).toBeInTheDocument();
    expect(within(sidebar).getByRole('link', { name: 'Notes' })).toBeInTheDocument();
    expect(within(sidebar).getByRole('link', { name: 'Fleet overview' })).toHaveAttribute('aria-current', 'page');
    const labels = within(sidebar)
        .getAllByText(/^(Dashboards|Resources|Admin)$/)
        .map((label) => label.textContent);
    expect(labels).toEqual(['Dashboards', 'Resources', 'Admin']);
    expect(within(sidebar).getAllByRole('link').at(-1)).toHaveAccessibleName('Roles');
});

test('known icons draw, others fall back to a monogram', () => {
    withNavigation();

    const sidebar = screen.getByRole('navigation', { name: 'Main' });
    expect(within(sidebar).getByRole('link', { name: 'Cars' }).querySelector('svg')).not.toBeNull();
    expect(within(sidebar).getByRole('link', { name: 'Drivers' }).querySelector('svg')).toBeNull();
    expect(within(sidebar).getByRole('link', { name: 'Drivers' })).toHaveTextContent('D');
});

test('a group collapses and expands', async () => {
    withNavigation();

    const sidebar = screen.getByRole('navigation', { name: 'Main' });
    await userEvent.click(within(sidebar).getByRole('button', { name: 'Fleet' }));

    expect(within(sidebar).queryByRole('link', { name: 'Cars' })).not.toBeInTheDocument();
    expect(within(sidebar).getByRole('button', { name: 'Fleet' })).toHaveAttribute('aria-expanded', 'false');
    await userEvent.click(within(sidebar).getByRole('button', { name: 'Fleet' }));
    expect(within(sidebar).getByRole('link', { name: 'Cars' })).toBeInTheDocument();
});

test('the sidebar collapses to icons and remembers it', async () => {
    window.localStorage.clear();
    const { unmount } = withNavigation();

    await userEvent.click(screen.getByRole('button', { name: 'Collapse sidebar' }));

    const sidebar = screen.getByRole('navigation', { name: 'Main' });
    expect(within(sidebar).getByRole('link', { name: 'Cars' })).toBeInTheDocument();
    expect(within(sidebar).queryByText('Resources')).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Expand sidebar' })).toBeInTheDocument();
    unmount();

    withNavigation();
    expect(screen.getByRole('button', { name: 'Expand sidebar' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Expand sidebar' }));
    expect(within(screen.getByRole('navigation', { name: 'Main' })).getByText('Resources')).toBeInTheDocument();
});

test('the theme button sits before the account menu', () => {
    dashboardIn(null);

    const theme = screen.getByRole('button', { name: /^Theme:/ });
    const account = screen.getByRole('button', { name: 'Account' });
    expect(theme.compareDocumentPosition(account) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
});

test('the bell sits between the theme button and the account menu, and hides without notifications', () => {
    const { unmount } = dashboardIn(null);

    const theme = screen.getByRole('button', { name: /^Theme:/ });
    const bell = screen.getByRole('button', { name: /^Notifications, / });
    const account = screen.getByRole('button', { name: 'Account' });
    expect(theme.compareDocumentPosition(bell) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(bell.compareDocumentPosition(account) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    unmount();

    renderPage('Panel/Dashboard', Dashboard, { ...example<DashboardProps>('Panel/Dashboard'), notifications: null });
    expect(screen.queryByRole('button', { name: /^Notifications/ })).not.toBeInTheDocument();
});

test('the bell needs only the notifications prop, not a described user', () => {
    renderPage('Panel/Dashboard', Dashboard, { ...example<DashboardProps>('Panel/Dashboard'), auth: { user: null } });

    expect(screen.getByRole('button', { name: /^Notifications, / })).toBeInTheDocument();
});

test('a crowded header truncates instead of wrapping', () => {
    dashboardIn({ current: acme, options: [acme, globex] });

    expect(within(screen.getByRole('button', { name: 'Account' })).getByText('Ada Admin')).toHaveClass('truncate', 'whitespace-nowrap');
    expect(screen.getByRole('navigation', { name: 'Breadcrumb' })).toHaveClass('min-w-0', 'flex-1', 'overflow-hidden', 'whitespace-nowrap');
    expect(screen.getByRole('combobox', { name: /search/i }).parentElement?.parentElement).toHaveClass('min-w-32', 'shrink');
});
