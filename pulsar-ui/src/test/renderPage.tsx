import { App, router } from '@inertiajs/react';
import { render } from '@testing-library/react';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import type { ComponentType } from 'react';
import { vi } from 'vitest';

export function example<Props>(component: string): Props {
    const file = resolve(__dirname, '../../../docs/protocol/examples', `${component.replace('/', '-')}.json`);

    return JSON.parse(readFileSync(file, 'utf8'));
}

export function renderPage<Props extends object>(
    component: string,
    Page: ComponentType<Props>,
    props: Props,
    flash: Record<string, unknown> = {},
    url = '/admin',
) {
    const visits = vi.spyOn(router, 'visit').mockImplementation(() => undefined as never);
    const page = { component, props, url, version: 'test', flash, clearHistory: false, encryptHistory: false };
    const rendered = render(
        <App
            initialPage={page as never}
            initialComponent={Page as never}
            resolveComponent={() => Page as never}
        />,
    );

    return { ...rendered, visits };
}
