import { act, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import { applyTheme, storedTheme, useTheme } from './theme';

let osDark = false;
let listeners: ((event: { matches: boolean }) => void)[] = [];

function setOsDark(matches: boolean) {
    osDark = matches;
    act(() => listeners.forEach((listener) => listener({ matches })));
}

beforeEach(() => {
    osDark = false;
    listeners = [];
    vi.stubGlobal('matchMedia', () => ({
        get matches() {
            return osDark;
        },
        addEventListener: (_: string, listener: (event: { matches: boolean }) => void) => listeners.push(listener),
        removeEventListener: (_: string, listener: (event: { matches: boolean }) => void) => {
            listeners = listeners.filter((other) => other !== listener);
        },
    }));
});

afterEach(() => {
    vi.unstubAllGlobals();
    window.localStorage.clear();
    document.documentElement.classList.remove('dark');
});

const isDark = () => document.documentElement.classList.contains('dark');

test('storedTheme returns system for a missing or unknown value', () => {
    expect(storedTheme()).toBe('system');
    window.localStorage.setItem('pulsar:theme', 'blue');
    expect(storedTheme()).toBe('system');
    window.localStorage.setItem('pulsar:theme', 'dark');
    expect(storedTheme()).toBe('dark');
});

test('storedTheme returns system when storage throws', () => {
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => {
        throw new Error('denied');
    });
    expect(storedTheme()).toBe('system');
    vi.restoreAllMocks();
});

test('applyTheme dark and light set and clear the class', () => {
    applyTheme('dark');
    expect(isDark()).toBe(true);
    applyTheme('light');
    expect(isDark()).toBe(false);
});

test('system follows the OS live', () => {
    renderHook(() => useTheme());
    expect(isDark()).toBe(false);

    setOsDark(true);
    expect(isDark()).toBe(true);
});

test('an explicit choice ignores the OS', () => {
    const { result } = renderHook(() => useTheme());

    act(() => result.current[1]('light'));
    setOsDark(true);

    expect(isDark()).toBe(false);
    expect(result.current[0]).toBe('light');
    expect(window.localStorage.getItem('pulsar:theme')).toBe('light');
});
