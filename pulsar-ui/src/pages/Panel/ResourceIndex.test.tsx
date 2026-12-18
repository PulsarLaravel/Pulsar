import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import type { ResourceIndexProps } from '@/protocol';
import { example, renderPage } from '@/test/renderPage';

import ResourceIndex from './ResourceIndex';

afterEach(() => vi.restoreAllMocks());

// The example shows an active sort; these tests start from the default order unless they set one.
const props = (): ResourceIndexProps => ({ ...example<ResourceIndexProps>('Panel/ResourceIndex'), sort: { field: 'id', direction: 'desc', label: 'Newest first', default: true, default_field: 'id', default_direction: 'desc' } });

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

test('pagination reads previous, the range, then next, and keeps the search', () => {
    const paged = props();
    paged.search = 'FLT';
    paged.pagination = { page: 2, per_page: 25, total: 60, last_page: 3 };
    renderPage('Panel/ResourceIndex', ResourceIndex, paged);

    const navigation = screen.getByRole('navigation', { name: 'Pagination' });
    expect(navigation).toHaveTextContent(/^Previous\s*Showing 26–\d+ of 60 · Newest first\s*Next$/);
    expect(within(navigation).getByRole('link', { name: 'Previous' })).toHaveAttribute(
        'href',
        '/admin/resources/cars?search=FLT&page=1',
    );
    expect(within(navigation).getByRole('link', { name: 'Next' })).toHaveAttribute(
        'href',
        '/admin/resources/cars?search=FLT&page=3',
    );
});

test('the last page disables next and the first page disables previous', () => {
    const last = props();
    last.pagination = { page: 3, per_page: 25, total: 60, last_page: 3 };
    const { unmount } = renderPage('Panel/ResourceIndex', ResourceIndex, last);
    const lastNavigation = screen.getByRole('navigation', { name: 'Pagination' });
    expect(within(lastNavigation).queryByRole('link', { name: 'Next' })).not.toBeInTheDocument();
    expect(within(lastNavigation).getByRole('button', { name: 'Next' })).toBeDisabled();
    expect(within(lastNavigation).getByRole('link', { name: 'Previous' })).toBeInTheDocument();
    unmount();

    const first = props();
    first.pagination = { page: 1, per_page: 25, total: 60, last_page: 3 };
    renderPage('Panel/ResourceIndex', ResourceIndex, first);
    const firstNavigation = screen.getByRole('navigation', { name: 'Pagination' });
    expect(within(firstNavigation).queryByRole('link', { name: 'Previous' })).not.toBeInTheDocument();
    expect(within(firstNavigation).getByRole('button', { name: 'Previous' })).toBeDisabled();
});

test('a single page shows only its range and order', () => {
    renderPage('Panel/ResourceIndex', ResourceIndex, props());

    const footer = screen.getByRole('navigation', { name: 'Pagination' });
    expect(footer).toHaveTextContent(/^Showing 1–\d+ of \d+ · Newest first$/);
    expect(within(footer).queryByRole('button')).not.toBeInTheDocument();
    expect(within(footer).queryByRole('link')).not.toBeInTheDocument();
});

test('choosing a filter visits the index without a page number', async () => {
    const { visits } = renderPage('Panel/ResourceIndex', ResourceIndex, { ...props(), search: '' });

    await userEvent.click(screen.getByRole('button', { name: /^Filters/ }));
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Status' }), 'Maintenance');

    expect(visits).toHaveBeenCalledWith('/admin/resources/cars?filter_status=maintenance', expect.anything());
});

test('page links and searches keep the active filters', async () => {
    const paged = props();
    paged.search = 'FLT';
    paged.pagination = { page: 2, per_page: 25, total: 60, last_page: 3 };
    paged.filters = paged.filters.map((filter) =>
        filter.kind === 'select' && filter.key === 'fuel_type' ? { ...filter, value: 'gas' } : filter,
    );
    const { visits } = renderPage('Panel/ResourceIndex', ResourceIndex, paged);

    const navigation = screen.getByRole('navigation', { name: 'Pagination' });
    expect(within(navigation).getByRole('link', { name: 'Next' })).toHaveAttribute(
        'href',
        '/admin/resources/cars?search=FLT&filter_fuel_type=gas&page=3',
    );

    const search = screen.getByRole('searchbox', { name: 'Search Cars' });
    await userEvent.clear(search);
    await userEvent.type(search, 'Benz{Enter}');
    expect(visits).toHaveBeenCalledWith('/admin/resources/cars?search=Benz&filter_fuel_type=gas', expect.anything());
});

test('the index links to the resource lenses', () => {
    renderPage('Panel/ResourceIndex', ResourceIndex, props());

    expect(screen.getByRole('link', { name: 'High mileage' })).toHaveAttribute(
        'href',
        '/admin/resources/cars/lenses/high-mileage',
    );
});


test('clicking a row opens its detail page', async () => {
    const { visits } = renderPage('Panel/ResourceIndex', ResourceIndex, props());

    await userEvent.click(within(screen.getByRole('row', { name: /FLT-0001/ })).getByText('8,250 mi'));

    expect(visits).toHaveBeenCalledTimes(1);
    expect(visits.mock.calls[0][0]).toBe('/admin/resources/cars/1');
});

test('clicking a link or checkbox in a row does only that', async () => {
    const { visits } = renderPage('Panel/ResourceIndex', ResourceIndex, props());
    const row = screen.getByRole('row', { name: /FLT-0001/ });

    await userEvent.click(within(row).getByRole('checkbox'));
    expect(visits).not.toHaveBeenCalled();

    await userEvent.click(within(row).getByRole('link', { name: "Acme O'Hare Garage" }));
    expect(visits).toHaveBeenCalledTimes(1);
    expect(visits).toHaveBeenCalledWith('/admin/resources/locations/1', expect.anything());
});

test('a row the user cannot view is not clickable', async () => {
    const hidden = props();
    hidden.rows[0].can.view = false;
    const { visits } = renderPage('Panel/ResourceIndex', ResourceIndex, hidden);

    await userEvent.click(within(screen.getByRole('row', { name: /FLT-0001/ })).getByText('8,250 mi'));

    expect(visits).not.toHaveBeenCalled();
});

test('the footer range has thousands separators', () => {
    const paged = props();
    paged.search = '';
    paged.pagination = { page: 41, per_page: 25, total: 2674, last_page: 107 };
    renderPage('Panel/ResourceIndex', ResourceIndex, paged);

    const navigation = screen.getByRole('navigation', { name: 'Pagination' });
    expect(within(navigation).getByText(/^Showing 1,001–1,\d{3} of 2,674/)).toBeInTheDocument();
});

test('the footer has no page numbers, only previous and next around the range', () => {
    const paged = props();
    paged.search = '';
    paged.pagination = { page: 5, per_page: 25, total: 320, last_page: 13 };
    renderPage('Panel/ResourceIndex', ResourceIndex, paged);

    const navigation = screen.getByRole('navigation', { name: 'Pagination' });
    expect(within(navigation).getByText('Showing 101–101 of 320 · Newest first')).toBeInTheDocument();
    expect(within(navigation).queryByRole('link', { name: /^Page \d+$/ })).not.toBeInTheDocument();
    expect(within(navigation).getByRole('link', { name: 'Next' })).toHaveAttribute('href', '/admin/resources/cars?page=6');
});

test('the table frames its rows and its footer together', () => {
    renderPage('Panel/ResourceIndex', ResourceIndex, props());

    const table = screen.getByRole('table');
    const footer = screen.getByRole('navigation', { name: 'Pagination' });
    expect(table.closest('[data-slot="resource-table"]')).toContainElement(footer);
});

test('rows have no visible view button, only a link that keyboard focus reveals', () => {
    renderPage('Panel/ResourceIndex', ResourceIndex, props());

    const view = within(screen.getByRole('row', { name: /FLT-0001/ })).getByRole('link', { name: 'View' });
    expect(view).toHaveClass('sr-only', 'focus:not-sr-only');
    expect(view.querySelector('svg')).toBeNull();
});

function sortable(sort: ResourceIndexProps['sort']): ResourceIndexProps {
    const sorted = props();
    sorted.search = 'FLT';
    sorted.sort = sort;
    sorted.pagination = { page: 2, per_page: 25, total: 60, last_page: 3 };
    sorted.filters = sorted.filters.map((filter) =>
        filter.kind === 'select' && filter.key === 'fuel_type' ? { ...filter, value: 'gas' } : filter,
    );

    return sorted;
}

test.each([
    [{ field: 'id', direction: 'desc' as const, label: 'Newest first', default: true, default_field: 'id', default_direction: 'desc' as const }, '/admin/resources/cars?search=FLT&filter_fuel_type=gas&sort=mileage&direction=asc'],
    [{ field: 'mileage', direction: 'asc' as const, label: 'Chosen', default: false, default_field: 'id', default_direction: 'desc' as const }, '/admin/resources/cars?search=FLT&filter_fuel_type=gas&sort=mileage&direction=desc'],
    [{ field: 'mileage', direction: 'desc' as const, label: 'Chosen', default: false, default_field: 'id', default_direction: 'desc' as const }, '/admin/resources/cars?search=FLT&filter_fuel_type=gas'],
])('from sort %o a click on the heading visits %s, keeping search and filters and dropping the page', async (sort, url) => {
    const { visits } = renderPage('Panel/ResourceIndex', ResourceIndex, sortable(sort));

    await userEvent.click(screen.getByRole('button', { name: 'Mileage' }));

    expect(visits).toHaveBeenCalledTimes(1);
    expect(visits).toHaveBeenCalledWith(url, expect.objectContaining({ preserveState: true, preserveScroll: true }));
});

test('clicking another heading sorts by it ascending', async () => {
    const { visits } = renderPage('Panel/ResourceIndex', ResourceIndex, sortable({ field: 'mileage', direction: 'desc', label: 'Chosen', default: false, default_field: 'id', default_direction: 'desc' }));

    await userEvent.click(screen.getByRole('button', { name: 'Year' }));

    expect(visits).toHaveBeenCalledWith('/admin/resources/cars?search=FLT&filter_fuel_type=gas&sort=year&direction=asc', expect.anything());
});

test('the sorted heading says so, and the others do not', () => {
    const { unmount } = renderPage('Panel/ResourceIndex', ResourceIndex, sortable({ field: 'mileage', direction: 'desc', label: 'Chosen', default: false, default_field: 'id', default_direction: 'desc' }));
    expect(screen.getByRole('columnheader', { name: 'Mileage' })).toHaveAttribute('aria-sort', 'descending');
    expect(screen.getByRole('columnheader', { name: 'Year' })).not.toHaveAttribute('aria-sort');
    unmount();

    renderPage('Panel/ResourceIndex', ResourceIndex, sortable({ field: 'mileage', direction: 'asc', label: 'Chosen', default: false, default_field: 'id', default_direction: 'desc' }));
    expect(screen.getByRole('columnheader', { name: 'Mileage' })).toHaveAttribute('aria-sort', 'ascending');
});

test('a heading that cannot sort is plain text', () => {
    const unsortable = props();
    unsortable.fields = unsortable.fields.map((field) => field.attribute === 'status' ? { ...field, sortable: false } : field);
    renderPage('Panel/ResourceIndex', ResourceIndex, unsortable);

    expect(screen.getByRole('columnheader', { name: 'Status' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Status' })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Mileage' })).toBeInTheDocument();
});

test('page links, searches and filters keep the sort', async () => {
    const { visits } = renderPage('Panel/ResourceIndex', ResourceIndex, sortable({ field: 'mileage', direction: 'desc', label: 'Chosen', default: false, default_field: 'id', default_direction: 'desc' }));

    expect(within(screen.getByRole('navigation', { name: 'Pagination' })).getByRole('link', { name: 'Next' })).toHaveAttribute(
        'href',
        '/admin/resources/cars?search=FLT&filter_fuel_type=gas&sort=mileage&direction=desc&page=3',
    );

    const search = screen.getByRole('searchbox', { name: 'Search Cars' });
    await userEvent.clear(search);
    await userEvent.type(search, 'Benz{Enter}');
    expect(visits).toHaveBeenCalledWith(
        '/admin/resources/cars?search=Benz&filter_fuel_type=gas&sort=mileage&direction=desc',
        expect.anything(),
    );
});

test.each([
    ['changing the sort', async () => { await userEvent.click(screen.getByRole('button', { name: 'Mileage' })); }],
    ['changing a filter', async () => {
        await userEvent.click(screen.getByRole('button', { name: /^Filters/ }));
        await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Status' }), 'Maintenance');
    }],
    ['submitting a search', async () => { await userEvent.type(screen.getByRole('searchbox', { name: 'Search Cars' }), 'Benz{Enter}'); }],
])('%s clears the bulk selection, since rows reorder or vanish', async (_name, change) => {
    renderPage('Panel/ResourceIndex', ResourceIndex, props());
    const row = screen.getByRole('row', { name: /FLT-0001/ });

    await userEvent.click(within(row).getByRole('checkbox'));
    expect(within(row).getByRole('checkbox')).toBeChecked();

    await change();

    expect(screen.getAllByRole('checkbox').filter((box) => (box as HTMLInputElement).checked)).toHaveLength(0);
});

test('clearing a search clears the bulk selection and drops the search from the visit', async () => {
    const { visits } = renderPage('Panel/ResourceIndex', ResourceIndex, { ...props(), search: 'x' });
    const row = screen.getByRole('row', { name: /FLT-0001/ });

    await userEvent.click(within(row).getByRole('checkbox'));
    expect(within(row).getByRole('checkbox')).toBeChecked();

    await userEvent.clear(screen.getByRole('searchbox', { name: 'Search Cars' }));
    await userEvent.type(screen.getByRole('searchbox', { name: 'Search Cars' }), '{Enter}');

    expect(visits).toHaveBeenCalledWith('/admin/resources/cars', expect.anything());
    expect(screen.getAllByRole('checkbox').filter((box) => (box as HTMLInputElement).checked)).toHaveLength(0);
});

test('a default order on a visible column marks its heading, and the footer does not repeat it', () => {
    renderPage('Panel/ResourceIndex', ResourceIndex, { ...props(), sort: { field: 'mileage', direction: 'desc', label: 'Mileage', default: true, default_field: 'mileage', default_direction: 'desc' } });

    expect(screen.getByRole('columnheader', { name: 'Mileage' })).toHaveAttribute('aria-sort', 'descending');
    expect(screen.getByRole('columnheader', { name: 'Year' })).not.toHaveAttribute('aria-sort');
    expect(screen.getByRole('navigation', { name: 'Pagination' })).toHaveTextContent(/^Showing 1–\d+ of \d+$/);
});

test('the default id order names itself in the footer and marks no heading', () => {
    renderPage('Panel/ResourceIndex', ResourceIndex, props());

    expect(screen.getByRole('navigation', { name: 'Pagination' })).toHaveTextContent(/^Showing 1–\d+ of \d+ · Newest first$/);
    expect(screen.getAllByRole('columnheader').filter((header) => header.hasAttribute('aria-sort'))).toHaveLength(0);
});

test('a default order on a hidden column names it and its direction in the footer', () => {
    renderPage('Panel/ResourceIndex', ResourceIndex, { ...props(), sort: { field: 'created_at', direction: 'desc', label: 'Created', default: true, default_field: 'created_at', default_direction: 'desc' } });

    expect(screen.getByRole('navigation', { name: 'Pagination' })).toHaveTextContent(/^Showing 1–\d+ of \d+ · Sorted by Created, descending$/);
    expect(screen.getAllByRole('columnheader').filter((header) => header.hasAttribute('aria-sort'))).toHaveLength(0);
});

test('a default on a visible column that cannot sort is named in the footer, not marked', () => {
    const unsortable = props();
    unsortable.fields = unsortable.fields.map((field) => field.attribute === 'status' ? { ...field, sortable: false } : field);
    unsortable.sort = { field: 'status', direction: 'desc', label: 'Status', default: true, default_field: 'status', default_direction: 'desc' };
    renderPage('Panel/ResourceIndex', ResourceIndex, unsortable);

    expect(screen.getAllByRole('columnheader').filter((header) => header.hasAttribute('aria-sort'))).toHaveLength(0);
    expect(screen.getByRole('navigation', { name: 'Pagination' })).toHaveTextContent(/^Showing 1–\d+ of \d+ · Sorted by Status, descending$/);
});

test('a chosen sort on a visible column marks it and leaves the footer to the range', () => {
    renderPage('Panel/ResourceIndex', ResourceIndex, { ...props(), sort: { field: 'year', direction: 'asc', label: 'Year', default: false, default_field: 'id', default_direction: 'desc' } });

    expect(screen.getByRole('columnheader', { name: 'Year' })).toHaveAttribute('aria-sort', 'ascending');
    expect(screen.getByRole('navigation', { name: 'Pagination' })).toHaveTextContent(/^Showing 1–\d+ of \d+$/);
});

function mileageSort(direction: 'asc' | 'desc', isDefault: boolean, defaultDirection: 'asc' | 'desc'): ResourceIndexProps['sort'] {
    return { field: 'mileage', direction, label: 'Mileage', default: isDefault, default_field: 'mileage', default_direction: defaultDirection };
}

test.each([
    ['descending', 'desc' as const, 'asc' as const],
    ['ascending', 'asc' as const, 'desc' as const],
])('the %s default column goes to the other direction, then back to the default', async (_name, direction, opposite) => {
    const { visits, unmount } = renderPage('Panel/ResourceIndex', ResourceIndex, { ...props(), search: 'FLT', sort: mileageSort(direction, true, direction) });
    await userEvent.click(screen.getByRole('button', { name: 'Mileage' }));
    expect(visits).toHaveBeenLastCalledWith(`/admin/resources/cars?search=FLT&sort=mileage&direction=${opposite}`, expect.anything());
    unmount();
    visits.mockClear();

    renderPage('Panel/ResourceIndex', ResourceIndex, { ...props(), search: 'FLT', sort: mileageSort(opposite, false, direction) });
    expect(screen.getByRole('columnheader', { name: 'Mileage' })).toHaveAttribute('aria-sort', opposite === 'asc' ? 'ascending' : 'descending');
    await userEvent.click(screen.getByRole('button', { name: 'Mileage' }));
    expect(visits).toHaveBeenCalledTimes(1);
    expect(visits).toHaveBeenCalledWith('/admin/resources/cars?search=FLT', expect.anything());
});

test.each([
    ['ascending', 'asc' as const, '/admin/resources/cars?sort=year&direction=desc'],
    ['descending', 'desc' as const, '/admin/resources/cars'],
])('after a fresh load onto a chosen %s sort, another column moves on in its cycle', async (_name, direction, url) => {
    const { visits } = renderPage('Panel/ResourceIndex', ResourceIndex, {
        ...props(),
        search: '',
        sort: { field: 'year', direction, label: 'Year', default: false, default_field: 'mileage', default_direction: 'desc' },
    });

    await userEvent.click(screen.getByRole('button', { name: 'Year' }));

    expect(visits).toHaveBeenCalledWith(url, expect.anything());
});

test('the default column starts at the other direction while another column is chosen', async () => {
    const { visits } = renderPage('Panel/ResourceIndex', ResourceIndex, {
        ...props(),
        search: '',
        sort: { field: 'year', direction: 'asc', label: 'Year', default: false, default_field: 'mileage', default_direction: 'desc' },
    });

    await userEvent.click(screen.getByRole('button', { name: 'Mileage' }));

    expect(visits).toHaveBeenCalledWith('/admin/resources/cars?sort=mileage&direction=asc', expect.anything());
});
