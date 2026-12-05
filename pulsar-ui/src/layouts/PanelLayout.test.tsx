import { screen } from '@testing-library/react';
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

    expect(screen.queryByLabelText('Team')).not.toBeInTheDocument();
    expect(screen.queryByText('Acme Holdings')).not.toBeInTheDocument();
});

test('one team shows its name without a select', () => {
    dashboardIn({ current: acme, options: [acme] });

    expect(screen.getByText('Acme Holdings')).toBeInTheDocument();
    expect(screen.queryByRole('combobox', { name: 'Team' })).not.toBeInTheDocument();
});

test('choosing another team posts it', async () => {
    const { visits } = dashboardIn({ current: acme, options: [acme, globex] });

    const select = screen.getByRole('combobox', { name: 'Team' });
    expect(select).toHaveValue('1');
    await userEvent.selectOptions(select, '2');

    expect(visits).toHaveBeenCalledWith('/admin/team', expect.objectContaining({ method: 'post', data: { team: '2' } }));
});

test('a panel that does not describe its users still offers search and sign out', async () => {
    const { visits } = renderPage('Panel/Dashboard', Dashboard, { ...example<DashboardProps>('Panel/Dashboard'), auth: { user: null } });

    expect(screen.getByRole('combobox', { name: /search/i })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Sign out' }));

    expect(visits).toHaveBeenCalledWith('/admin/logout', expect.objectContaining({ method: 'post' }));
});
