import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import type { DashboardProps } from '@/protocol';
import { example, renderPage } from '@/test/renderPage';

import Dashboard from './Dashboard';

afterEach(() => vi.restoreAllMocks());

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

    await userEvent.click(screen.getByRole('button', { name: 'Sign out' }));

    expect(visits).toHaveBeenCalledWith('/admin/logout', expect.objectContaining({ method: 'post' }));
});
