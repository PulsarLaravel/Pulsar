import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import type { LoginProps } from '@/protocol';
import { example, renderPage } from '@/test/renderPage';

import Login from './Login';

afterEach(() => vi.restoreAllMocks());

test('asks for email, password and remember me', () => {
    renderPage('Panel/Login', Login, example<LoginProps>('Panel/Login'));

    expect(screen.getByLabelText('Email')).toBeInTheDocument();
    expect(screen.getByLabelText('Password')).toHaveAttribute('type', 'password');
    expect(screen.getByLabelText('Remember me')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Sign in' })).toBeInTheDocument();
});

test('shows the credentials error from the server', () => {
    const props = { ...example<LoginProps>('Panel/Login'), errors: { email: 'These credentials do not match our records.' } };
    renderPage('Panel/Login', Login, props);

    expect(screen.getByText('These credentials do not match our records.')).toBeInTheDocument();
});

test('posts the credentials to the panel login route', async () => {
    const { visits } = renderPage('Panel/Login', Login, example<LoginProps>('Panel/Login'));

    await userEvent.type(screen.getByLabelText('Email'), 'admin@fleet.test');
    await userEvent.type(screen.getByLabelText('Password'), 'password');
    await userEvent.click(screen.getByRole('button', { name: 'Sign in' }));

    expect(visits).toHaveBeenCalledWith(
        expect.stringContaining('/admin/login'),
        expect.objectContaining({ method: 'post' }),
    );
});
