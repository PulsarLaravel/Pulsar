import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import type { TokensProps } from '@/protocol';
import { example, renderPage } from '@/test/renderPage';

import Tokens from './Tokens';

afterEach(() => vi.restoreAllMocks());

function props(): TokensProps {
    return example<TokensProps>('Panel/Tokens');
}

test('lists the admin tokens with when they were last used', () => {
    renderPage('Panel/Tokens', Tokens, props());

    const rows = screen.getAllByRole('row').slice(1);
    expect(rows).toHaveLength(2);
    expect(within(rows[0]).getByText('Claude Code')).toBeInTheDocument();
    expect(within(rows[1]).getByText('Never')).toBeInTheDocument();
    expect(screen.getByText('http://localhost/admin/mcp')).toBeInTheDocument();
});

test('creating a token posts its name', async () => {
    const { visits } = renderPage('Panel/Tokens', Tokens, props());

    await userEvent.type(screen.getByLabelText('Name'), 'Laptop');
    await userEvent.click(screen.getByRole('button', { name: 'Create token' }));

    expect(visits).toHaveBeenCalledWith('/admin/tokens', expect.objectContaining({ method: 'post' }));
    expect(visits.mock.calls[0][1]?.data).toEqual({ name: 'Laptop' });
});

test('a new token is shown once from the flash', () => {
    renderPage('Panel/Tokens', Tokens, props(), { token: 'panel_0123456789abcdef0123456789abcdef01234567' });

    expect(screen.getByText('panel_0123456789abcdef0123456789abcdef01234567')).toBeInTheDocument();
    expect(screen.getByText(/won't be shown again/)).toBeInTheDocument();
});

test('revoking asks first and then deletes the token', async () => {
    const { visits } = renderPage('Panel/Tokens', Tokens, props());

    await userEvent.click(screen.getAllByRole('button', { name: 'Revoke' })[0]);
    await userEvent.click(within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Revoke' }));

    expect(visits).toHaveBeenCalledWith('/admin/tokens/2', expect.objectContaining({ method: 'delete' }));
});

test('the user menu links to the tokens page only when it exists', async () => {
    const shown = props();
    const { unmount } = renderPage('Panel/Tokens', Tokens, { ...shown, auth: { user: { id: 1, name: 'Ada Admin', email: 'admin@fleet.test' } } });
    await userEvent.click(screen.getByRole('button', { name: 'Account' }));
    expect(screen.getByRole('link', { name: 'API tokens' })).toHaveAttribute('href', '/admin/tokens');
    unmount();

    renderPage('Panel/Tokens', Tokens, { ...shown, auth: { user: { id: 1, name: 'Ada Admin', email: 'admin@fleet.test' } }, panel: { ...shown.panel, tokens_url: null } });
    await userEvent.click(screen.getByRole('button', { name: 'Account' }));
    expect(screen.queryByRole('link', { name: 'API tokens' })).not.toBeInTheDocument();
});
