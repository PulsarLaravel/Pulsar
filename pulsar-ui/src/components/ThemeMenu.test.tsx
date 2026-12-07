import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test } from 'vitest';

import { ThemeMenu } from './ThemeMenu';

afterEach(() => {
    window.localStorage.clear();
    document.documentElement.classList.remove('dark');
});

test('the button shows the current theme', () => {
    const { unmount } = render(<ThemeMenu />);
    expect(screen.getByRole('button', { name: 'Theme: System' })).toBeInTheDocument();
    unmount();

    window.localStorage.setItem('pulsar:theme', 'dark');
    render(<ThemeMenu />);
    expect(screen.getByRole('button', { name: 'Theme: Dark' })).toBeInTheDocument();
});

test('choosing dark applies and remembers it', async () => {
    render(<ThemeMenu />);

    await userEvent.click(screen.getByRole('button', { name: 'Theme: System' }));
    await userEvent.click(screen.getByRole('menuitemradio', { name: 'Dark' }));

    expect(document.documentElement).toHaveClass('dark');
    expect(window.localStorage.getItem('pulsar:theme')).toBe('dark');
    expect(screen.getByRole('button', { name: 'Theme: Dark' })).toBeInTheDocument();
    expect(screen.queryByRole('menu')).not.toBeInTheDocument();
});

test('the current choice is checked', async () => {
    render(<ThemeMenu />);

    await userEvent.click(screen.getByRole('button', { name: 'Theme: System' }));

    expect(screen.getAllByRole('menuitemradio').map((item) => item.textContent)).toEqual(['Light', 'Dark', 'System']);
    expect(screen.getByRole('menuitemradio', { name: 'System' })).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByRole('menuitemradio', { name: 'Light' })).toHaveAttribute('aria-checked', 'false');
    expect(screen.getByRole('menuitemradio', { name: 'Dark' })).toHaveAttribute('aria-checked', 'false');
});
