import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import type { ResourceIndexProps } from '@/protocol';
import { example, renderPage } from '@/test/renderPage';

import ResourceIndex from './ResourceIndex';

afterEach(() => vi.restoreAllMocks());

const props = () => example<ResourceIndexProps>('Panel/ResourceIndex');

test('one column per index field', () => {
    renderPage('Panel/ResourceIndex', ResourceIndex, props());

    const headers = screen.getAllByRole('columnheader').map((header) => header.textContent);
    expect(headers).toEqual(expect.arrayContaining(props().fields.map((field) => field.label)));
});

test('rows show formatted values and option labels', () => {
    renderPage('Panel/ResourceIndex', ResourceIndex, props());

    const row = screen.getByRole('row', { name: /FLT-0001/ });
    expect(within(row).getByText('8,250 mi')).toBeInTheDocument();
    expect(within(row).getByText('2026')).toBeInTheDocument();
    expect(within(row).getByText("Acme O'Hare Garage")).toBeInTheDocument();
    expect(within(row).getByRole('link', { name: 'View' })).toHaveAttribute('href', '/admin/resources/cars/1');
});

test('create is offered only when allowed', () => {
    const { unmount } = renderPage('Panel/ResourceIndex', ResourceIndex, props());
    expect(screen.getByRole('link', { name: 'Create Car' })).toHaveAttribute('href', '/admin/resources/cars/new');
    unmount();

    const denied = props();
    denied.resource.can_create = false;
    renderPage('Panel/ResourceIndex', ResourceIndex, denied);
    expect(screen.queryByRole('link', { name: 'Create Car' })).not.toBeInTheDocument();
});

test('searching visits the index with the search term', async () => {
    const { visits } = renderPage('Panel/ResourceIndex', ResourceIndex, props());

    const search = screen.getByRole('searchbox', { name: 'Search Cars' });
    await userEvent.clear(search);
    await userEvent.type(search, 'Benz{Enter}');

    expect(visits).toHaveBeenCalledWith(expect.stringContaining('/admin/resources/cars?search=Benz'), expect.anything());
});

test('an empty page says so', () => {
    renderPage('Panel/ResourceIndex', ResourceIndex, { ...props(), rows: [] });

    expect(screen.getByText('No cars found.')).toBeInTheDocument();
});
