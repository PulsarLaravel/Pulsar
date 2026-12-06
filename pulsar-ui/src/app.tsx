import './app.css';

import { getInitialPageFromDOM } from '@inertiajs/core';
import { createInertiaApp, router } from '@inertiajs/react';
import { createRoot } from 'react-dom/client';

import { liveTransport, rememberLive } from '@/live';
import type { SharedProps } from '@/protocol';

const pages = import.meta.glob(['./pages/**/*.tsx', '!./pages/**/*.test.tsx'], { eager: true });

function liveSettings(props: unknown) {
    return (props as Partial<SharedProps> | undefined)?.panel?.live;
}

rememberLive(liveSettings((getInitialPageFromDOM('app') as { props?: unknown } | null)?.props));
router.on('navigate', (event) => rememberLive(liveSettings(event.detail.page.props)));

void createInertiaApp({
    live: liveTransport(),
    resolve: (name) => pages[`./pages/${name}.tsx`] as never,
    setup({ el, App, props }) {
        createRoot(el).render(<App {...props} />);
    },
});
