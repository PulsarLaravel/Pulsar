import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import type { LensProps } from '@/protocol';
import { example, renderPage } from '@/test/renderPage';

import Lens from './Lens';

afterEach(() => vi.restoreAllMocks());

const props = () => example<LensProps>('Panel/Lens');

test('the lens page names the lens and links back to its resource', () => {
    renderPage('Panel/Lens', Lens, props());

    expect(screen.getByRole('heading', { name: 'High mileage' })).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Back to Cars' })).toHaveAttribute('href', '/admin/resources/cars');
    expect(screen.getByRole('row', { name: /FLT-0001/ })).toBeInTheDocument();
});

test('filters on a lens stay on the lens', async () => {
    const { visits } = renderPage('Panel/Lens', Lens, { ...props(), search: '' });

    await userEvent.click(screen.getByRole('button', { name: /^Filters/ }));
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Status' }), 'Maintenance');

    expect(visits).toHaveBeenCalledWith(
        '/admin/resources/cars/lenses/high-mileage?filter_status=maintenance',
        expect.anything(),
    );
});

test('page links on a lens stay on the lens', () => {
    const paged = props();
    paged.search = '';
    paged.pagination = { page: 1, per_page: 25, total: 60, last_page: 3 };
    renderPage('Panel/Lens', Lens, paged);

    expect(screen.getByRole('link', { name: 'Next' })).toHaveAttribute(
        'href',
        '/admin/resources/cars/lenses/high-mileage?page=2',
    );
});

test('sorting a lens stays on the lens', async () => {
    const { visits } = renderPage('Panel/Lens', Lens, { ...props(), search: '', sort: { field: 'id', direction: 'desc', label: 'Newest first', default: true, default_field: 'id', default_direction: 'desc' } });

    await userEvent.click(screen.getByRole('button', { name: 'Mileage' }));
    expect(visits).toHaveBeenCalledWith(
        '/admin/resources/cars/lenses/high-mileage?sort=mileage&direction=asc',
        expect.objectContaining({ preserveScroll: true }),
    );
});

test('a sorted lens marks its heading and keeps the sort on its page links', () => {
    const sorted = { ...props(), search: '', sort: { field: 'mileage', direction: 'asc' as const, label: 'Chosen', default: false, default_field: 'id', default_direction: 'desc' as const } };
    sorted.pagination = { page: 1, per_page: 25, total: 60, last_page: 3 };
    renderPage('Panel/Lens', Lens, sorted);

    expect(screen.getByRole('columnheader', { name: 'Mileage' })).toHaveAttribute('aria-sort', 'ascending');
    expect(screen.getByRole('link', { name: 'Next' })).toHaveAttribute(
        'href',
        '/admin/resources/cars/lenses/high-mileage?sort=mileage&direction=asc&page=2',
    );
});
