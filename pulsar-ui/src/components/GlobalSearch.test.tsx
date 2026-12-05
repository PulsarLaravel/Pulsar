import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import ResourceIndex from '@/pages/Panel/ResourceIndex';
import type { ResourceIndexProps } from '@/protocol';
import { example, renderPage } from '@/test/renderPage';

afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
});

function answer(query: string) {
    return {
        query,
        groups: [
            { resource: { key: 'cars', label: 'Cars' }, results: [
                { id: 4, title: '2024 Tesla Model 3 · FLT-0004', href: '/admin/resources/cars/4' },
                { id: 2, title: '2023 Volvo XC40 · FLT-0002', href: '/admin/resources/cars/2' },
            ] },
            { resource: { key: 'drivers', label: 'Drivers' }, results: [
                { id: 1, title: 'Marcus Bell', href: '/admin/resources/drivers/1' },
            ] },
        ],
    };
}

function stubSearch() {
    const fetcher = vi.fn().mockImplementation((url: string) => {
        const query = new URL(url, 'http://panel.test').searchParams.get('q') ?? '';

        return Promise.resolve(new Response(JSON.stringify(answer(query)), { headers: { 'Content-Type': 'application/json' } }));
    });
    vi.stubGlobal('fetch', fetcher);

    return fetcher;
}

function page() {
    renderPage('Panel/ResourceIndex', ResourceIndex, example<ResourceIndexProps>('Panel/ResourceIndex'));
}

test('typing shows results grouped by resource', async () => {
    const fetcher = stubSearch();
    page();

    await userEvent.type(screen.getByRole('combobox', { name: 'Search everything' }), 'fl');

    const list = await screen.findByRole('listbox');
    expect(within(list).getByText('Cars')).toBeInTheDocument();
    expect(within(list).getByText('Drivers')).toBeInTheDocument();
    expect(within(list).getAllByRole('option').map((option) => option.textContent)).toEqual([
        '2024 Tesla Model 3 · FLT-0004',
        '2023 Volvo XC40 · FLT-0002',
        'Marcus Bell',
    ]);
    expect(fetcher).toHaveBeenLastCalledWith('/admin/search?q=fl', expect.anything());
});

test('one character searches nothing', async () => {
    const fetcher = stubSearch();
    page();

    await userEvent.type(screen.getByRole('combobox', { name: 'Search everything' }), 'f');

    expect(fetcher).not.toHaveBeenCalled();
    expect(screen.queryByRole('listbox')).not.toBeInTheDocument();
});

test('arrow keys and enter open a result', async () => {
    stubSearch();
    const { visits } = renderPage('Panel/ResourceIndex', ResourceIndex, example<ResourceIndexProps>('Panel/ResourceIndex'));
    const box = screen.getByRole('combobox', { name: 'Search everything' });

    await userEvent.type(box, 'fl');
    await screen.findByRole('listbox');
    await userEvent.keyboard('{ArrowDown}{ArrowDown}{Enter}');

    expect(visits).toHaveBeenCalledWith('/admin/resources/cars/2', expect.anything());
});

test('escape closes the results and slash focuses the box', async () => {
    stubSearch();
    page();
    const box = screen.getByRole('combobox', { name: 'Search everything' });

    await userEvent.keyboard('/');
    expect(box).toHaveFocus();
    await userEvent.type(box, 'fl');
    await screen.findByRole('listbox');
    await userEvent.keyboard('{Escape}');

    expect(screen.queryByRole('listbox')).not.toBeInTheDocument();
});
