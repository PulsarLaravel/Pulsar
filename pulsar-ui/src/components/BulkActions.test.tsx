import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import ResourceIndex from '@/pages/Panel/ResourceIndex';
import type { ResourceIndexProps } from '@/protocol';
import { archive, checkOut, retire } from '@/test/actions';
import { example, renderPage } from '@/test/renderPage';

afterEach(() => vi.restoreAllMocks());

function props(): ResourceIndexProps {
    const index = example<ResourceIndexProps>('Panel/ResourceIndex');
    const [first] = index.rows;
    index.rows = [3, 2, 1].map((id) => ({ ...structuredClone(first), id, can: { ...first.can, actions: ['archive', 'check-out'] } }));
    index.actions = [checkOut, archive, retire];
    index.search = '';

    return index;
}

test('rows have no checkboxes when no action is bulk', () => {
    renderPage('Panel/ResourceIndex', ResourceIndex, { ...props(), actions: [checkOut] });

    expect(screen.queryAllByRole('checkbox')).toHaveLength(0);
});

test('selecting rows shows the count and the bulk actions they can run', async () => {
    renderPage('Panel/ResourceIndex', ResourceIndex, props());

    await userEvent.click(screen.getByRole('checkbox', { name: 'Select car 3' }));
    await userEvent.click(screen.getByRole('checkbox', { name: 'Select car 1' }));

    expect(screen.getByText('2 selected')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Archive' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Check out' })).not.toBeInTheDocument();
});

test('a bulk action no selected row can run is hidden', async () => {
    renderPage('Panel/ResourceIndex', ResourceIndex, props());

    await userEvent.click(screen.getByRole('checkbox', { name: 'Select car 2' }));

    expect(screen.queryByRole('button', { name: 'Retire' })).not.toBeInTheDocument();
});

test('select all selects every row on the page', async () => {
    renderPage('Panel/ResourceIndex', ResourceIndex, props());

    await userEvent.click(screen.getByRole('checkbox', { name: 'Select all on this page' }));

    expect(screen.getByText('3 selected')).toBeInTheDocument();
});

test('running a bulk action posts the selected ids in row order', async () => {
    const { visits } = renderPage('Panel/ResourceIndex', ResourceIndex, props());

    await userEvent.click(screen.getByRole('checkbox', { name: 'Select car 1' }));
    await userEvent.click(screen.getByRole('checkbox', { name: 'Select car 3' }));
    await userEvent.click(screen.getByRole('button', { name: 'Archive' }));

    expect(visits).toHaveBeenCalledWith('/admin/resources/cars/actions/archive', expect.objectContaining({ method: 'post' }));
    expect(visits.mock.calls[0][1]?.data).toEqual({ ids: [3, 1] });
});
