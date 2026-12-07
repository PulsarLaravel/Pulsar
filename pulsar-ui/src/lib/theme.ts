import { useEffect, useState } from 'react';

export type Theme = 'light' | 'dark' | 'system';

const storageKey = 'pulsar:theme';
const darkQuery = '(prefers-color-scheme: dark)';

export function storedTheme(): Theme {
    try {
        const stored = window.localStorage.getItem(storageKey);

        return stored === 'light' || stored === 'dark'
            ? stored
            : 'system';
    } catch {
        return 'system';
    }
}

export function applyTheme(theme: Theme): void {
    const dark = theme === 'dark' || (theme === 'system' && window.matchMedia(darkQuery).matches);
    document.documentElement.classList.toggle('dark', dark);
}

export function useTheme(): [Theme, (theme: Theme) => void] {
    const [theme, setTheme] = useState(storedTheme);

    useEffect(() => {
        applyTheme(theme);
        if (theme !== 'system') {
            return;
        }
        const query = window.matchMedia(darkQuery);
        const follow = () => applyTheme('system');
        query.addEventListener('change', follow);

        return () => query.removeEventListener('change', follow);
    }, [theme]);

    function choose(next: Theme) {
        try {
            window.localStorage.setItem(storageKey, next);
        } catch {
            // The choice still applies for this page when storage is unavailable.
        }
        setTheme(next);
    }

    return [theme, choose];
}
