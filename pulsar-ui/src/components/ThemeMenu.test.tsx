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
    await userEvent.click(screen.getByRole('radio', { name: 'Dark' }));

    expect(document.documentElement).toHaveClass('dark');
    expect(window.localStorage.getItem('pulsar:theme')).toBe('dark');
    expect(screen.getByRole('button', { name: 'Theme: Dark' })).toBeInTheDocument();
    expect(screen.queryByRole('radiogroup')).not.toBeInTheDocument();
});

test('the current choice is checked', async () => {
    render(<ThemeMenu />);

    await userEvent.click(screen.getByRole('button', { name: 'Theme: System' }));

    expect(screen.getAllByRole('radio').map((item) => item.textContent)).toEqual(['Light', 'Dark', 'System']);
    expect(screen.getByRole('radio', { name: 'System' })).toBeChecked();
    expect(screen.getByRole('radio', { name: 'Light' })).not.toBeChecked();
    expect(screen.getByRole('radio', { name: 'Dark' })).not.toBeChecked();
});

test('the options are a labelled radio group, and opening focuses the current one', async () => {
    window.localStorage.setItem('pulsar:theme', 'dark');
    render(<ThemeMenu />);

    await userEvent.click(screen.getByRole('button', { name: 'Theme: Dark' }));

    expect(screen.queryByRole('menu')).not.toBeInTheDocument();
    expect(screen.getByRole('radiogroup', { name: 'Theme' })).toBeInTheDocument();
    expect(screen.getByRole('radio', { name: 'Dark' })).toHaveFocus();
});

test('arrow keys move through the options and apply them', async () => {
    render(<ThemeMenu />);

    await userEvent.click(screen.getByRole('button', { name: 'Theme: System' }));
    await userEvent.keyboard('{ArrowDown}');

    expect(screen.getByRole('radio', { name: 'Light' })).toHaveFocus();
    expect(screen.getByRole('radio', { name: 'Light' })).toBeChecked();
    expect(window.localStorage.getItem('pulsar:theme')).toBe('light');

    await userEvent.keyboard('{ArrowUp}');
    expect(screen.getByRole('radio', { name: 'System' })).toHaveFocus();
});
