import './app.css';

import { createInertiaApp } from '@inertiajs/react';
import { createRoot } from 'react-dom/client';

const pages = import.meta.glob(['./pages/**/*.tsx', '!./pages/**/*.test.tsx'], { eager: true });

void createInertiaApp({
    resolve: (name) => pages[`./pages/${name}.tsx`] as never,
    setup({ el, App, props }) {
        createRoot(el).render(<App {...props} />);
    },
});
