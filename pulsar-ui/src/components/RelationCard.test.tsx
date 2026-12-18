import { mergeDataIntoQueryString } from '@inertiajs/core';
import { router } from '@inertiajs/react';
import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import ResourceDetail from '@/pages/Panel/ResourceDetail';
import type { FieldDescriptor, RelationIndex, ResourceDetailProps, ResourceIndexProps } from '@/protocol';
import { example, renderPage } from '@/test/renderPage';

afterEach(() => vi.restoreAllMocks());

const carsField: FieldDescriptor = {
    attribute: 'cars',
    label: 'Cars',
    component: 'has_many',
    required: false,
    sortable: false,
    resource: 'cars',
    visibility: { index: false, detail: true, form: false },
};

function carsRelation(overrides: Partial<RelationIndex> = {}): RelationIndex {
    const index = example<ResourceIndexProps>('Panel/ResourceIndex');

    return {
        resource: index.resource,
        fields: index.fields.filter((field) => field.attribute !== 'location_id'),
        rows: [2, 1].map((id) => ({ ...index.rows[0], id })),
        pagination: { page: 1, per_page: 10, total: 12, last_page: 2 },
        search: '',
        sort: { field: 'id', direction: 'desc', label: 'Newest first', default: true, default_field: 'id', default_direction: 'desc' },
        create_href: '/admin/resources/cars/new?via=locations&via_id=1',
        ...overrides,
    };
}

function detail(relation?: RelationIndex): ResourceDetailProps {
    const props = example<ResourceDetailProps>('Panel/ResourceDetail');
    props.fields = [...props.fields, carsField];
    if (relation) {
        props.relations = { cars: relation };
    }

    return props;
}

test('a loaded relation shows its heading, rows and create link', () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, detail(carsRelation()));

    const card = screen.getByRole('region', { name: 'Cars' });
    expect(within(card).getAllByRole('row')).toHaveLength(3);
    expect(within(card).getByRole('link', { name: 'Create car' })).toHaveAttribute(
        'href',
        '/admin/resources/cars/new?via=locations&via_id=1',
    );
});

test('a relation the user cannot add to has no create link', () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, detail(carsRelation({ create_href: null })));

    const card = screen.getByRole('region', { name: 'Cars' });
    expect(within(card).queryByRole('link', { name: 'Create car' })).not.toBeInTheDocument();
});

test('searching reloads only that relation from its first page', async () => {
    const reload = vi.spyOn(router, 'reload').mockImplementation(() => undefined as never);
    renderPage('Panel/ResourceDetail', ResourceDetail, detail(carsRelation()));

    const card = screen.getByRole('region', { name: 'Cars' });
    await userEvent.type(within(card).getByRole('searchbox', { name: 'Search Cars' }), 'FLT-0002{Enter}');

    expect(reload).toHaveBeenCalledWith(
        expect.objectContaining({ only: ['relations.cars'], data: { cars_search: 'FLT-0002', cars_page: 1 } }),
    );
});

test('paging reloads only that relation', async () => {
    const reload = vi.spyOn(router, 'reload').mockImplementation(() => undefined as never);
    renderPage('Panel/ResourceDetail', ResourceDetail, detail(carsRelation()));

    const card = screen.getByRole('region', { name: 'Cars' });
    await userEvent.click(within(card).getByRole('button', { name: 'Next' }));

    expect(reload).toHaveBeenCalledWith(
        expect.objectContaining({ only: ['relations.cars'], data: { cars_search: '', cars_page: 2 } }),
    );
});

test('a relation still loading shows a skeleton', () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, detail());

    expect(screen.getByRole('status', { name: 'Loading cars' })).toBeInTheDocument();
});

test('relation fields are not listed among the record values', () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, detail(carsRelation()));

    const values = screen.getByRole('main').querySelector('dl');
    expect(values).not.toBeNull();
    expect(within(values as HTMLElement).queryByText('Cars')).not.toBeInTheDocument();
});

test('a morph_many relation renders as a card without a create link', () => {
    const props = detail();
    props.fields = [
        ...props.fields.filter((field) => field.attribute !== 'cars'),
        { ...carsField, attribute: 'unavailabilities', label: 'Unavailabilities', component: 'morph_many', resource: 'unavailabilities' },
    ];
    props.relations = { unavailabilities: carsRelation({ create_href: null }) };
    renderPage('Panel/ResourceDetail', ResourceDetail, props);

    const card = screen.getByRole('region', { name: 'Unavailabilities' });
    expect(within(card).getAllByRole('row')).toHaveLength(3);
    expect(within(card).queryByRole('link', { name: /^Create/ })).not.toBeInTheDocument();
});

function reloadData(reload: ReturnType<typeof vi.spyOn>) {
    return (reload.mock.calls[0][0] as { data: Record<string, unknown> }).data;
}

test('sorting reloads only that relation with its own params, from its first page', async () => {
    const reload = vi.spyOn(router, 'reload').mockImplementation(() => undefined as never);
    const paged = carsRelation({ search: 'FLT', pagination: { page: 2, per_page: 10, total: 12, last_page: 2 } });
    renderPage('Panel/ResourceDetail', ResourceDetail, detail(paged));

    const card = screen.getByRole('region', { name: 'Cars' });
    await userEvent.click(within(card).getByRole('button', { name: 'Mileage' }));

    expect(reload).toHaveBeenCalledWith(expect.objectContaining({ only: ['relations.cars'] }));
    expect(reloadData(reload)).toEqual({ cars_search: 'FLT', cars_page: 1, cars_sort: 'mileage', cars_direction: 'asc' });
});

test('a sorted relation marks its heading, sorts descending, then clears both params', async () => {
    const reload = vi.spyOn(router, 'reload').mockImplementation(() => undefined as never);
    const { unmount } = renderPage('Panel/ResourceDetail', ResourceDetail, detail(carsRelation({ sort: { field: 'mileage', direction: 'asc', label: 'Chosen', default: false, default_field: 'id', default_direction: 'desc' } })));

    let card = screen.getByRole('region', { name: 'Cars' });
    expect(within(card).getByRole('columnheader', { name: 'Mileage' })).toHaveAttribute('aria-sort', 'ascending');
    await userEvent.click(within(card).getByRole('button', { name: 'Mileage' }));
    expect(reloadData(reload)).toEqual({ cars_search: '', cars_page: 1, cars_sort: 'mileage', cars_direction: 'desc' });
    unmount();
    reload.mockClear();

    renderPage('Panel/ResourceDetail', ResourceDetail, detail(carsRelation({ sort: { field: 'mileage', direction: 'desc', label: 'Chosen', default: false, default_field: 'id', default_direction: 'desc' } })));
    card = screen.getByRole('region', { name: 'Cars' });
    await userEvent.click(within(card).getByRole('button', { name: 'Mileage' }));
    // Undefined drops the param from the URL Inertia reloads, so the default order comes back.
    expect(reloadData(reload)).toHaveProperty('cars_sort', undefined);
    expect(reloadData(reload)).toHaveProperty('cars_direction', undefined);
    expect(reloadData(reload)).toMatchObject({ cars_search: '', cars_page: 1 });
});

test('paging and searching a sorted relation keep its sort', async () => {
    const reload = vi.spyOn(router, 'reload').mockImplementation(() => undefined as never);
    renderPage('Panel/ResourceDetail', ResourceDetail, detail(carsRelation({ sort: { field: 'year', direction: 'desc', label: 'Chosen', default: false, default_field: 'id', default_direction: 'desc' } })));

    const card = screen.getByRole('region', { name: 'Cars' });
    await userEvent.click(within(card).getByRole('button', { name: 'Next' }));
    expect(reloadData(reload)).toEqual({ cars_search: '', cars_page: 2, cars_sort: 'year', cars_direction: 'desc' });

    reload.mockClear();
    const search = within(card).getByRole('searchbox', { name: 'Search Cars' });
    await userEvent.type(search, 'FLT{Enter}');
    expect(reloadData(reload)).toEqual({ cars_search: 'FLT', cars_page: 1, cars_sort: 'year', cars_direction: 'desc' });
});

test('undefined sort data drops the sort params from the URL Inertia builds', () => {
    const [url] = mergeDataIntoQueryString(
        'get',
        '/x?cars_sort=a&cars_direction=asc',
        { cars_sort: undefined, cars_direction: undefined },
    );

    expect(url).not.toContain('cars_sort');
    expect(url).not.toContain('cars_direction');
});

test('a relation card header counts with thousands separators', () => {
    renderPage(
        'Panel/ResourceDetail',
        ResourceDetail,
        detail(carsRelation({ pagination: { page: 1, per_page: 10, total: 2674, last_page: 268 } })),
    );

    const card = screen.getByRole('region', { name: 'Cars' });
    expect(within(card).getByText('2,674')).toBeInTheDocument();
});

test('a relation names its default id order in the footer and marks no heading', () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, detail(carsRelation()));

    const card = screen.getByRole('region', { name: 'Cars' });
    expect(within(card).getByRole('navigation', { name: 'Pagination' })).toHaveTextContent(/Showing 1–2 of 12 · Newest first/);
    expect(within(card).getAllByRole('columnheader').filter((header) => header.hasAttribute('aria-sort'))).toHaveLength(0);
});

test('a relation names a default order on a hidden column with its direction', () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, detail(carsRelation({ sort: { field: 'created_at', direction: 'asc', label: 'Created', default: true, default_field: 'created_at', default_direction: 'asc' } })));

    const card = screen.getByRole('region', { name: 'Cars' });
    expect(within(card).getByRole('navigation', { name: 'Pagination' })).toHaveTextContent(/Showing 1–2 of 12 · Sorted by Created, ascending/);
});

test('a relation marks its default column and toggles it to the other direction and back', async () => {
    const reload = vi.spyOn(router, 'reload').mockImplementation(() => undefined as never);
    const { unmount } = renderPage('Panel/ResourceDetail', ResourceDetail, detail(carsRelation({ sort: { field: 'mileage', direction: 'asc', label: 'Mileage', default: true, default_field: 'mileage', default_direction: 'asc' } })));

    let card = screen.getByRole('region', { name: 'Cars' });
    expect(within(card).getByRole('columnheader', { name: 'Mileage' })).toHaveAttribute('aria-sort', 'ascending');
    expect(within(card).getByRole('navigation', { name: 'Pagination' })).not.toHaveTextContent('·');
    await userEvent.click(within(card).getByRole('button', { name: 'Mileage' }));
    expect(reloadData(reload)).toMatchObject({ cars_sort: 'mileage', cars_direction: 'desc' });
    unmount();
    reload.mockClear();

    renderPage('Panel/ResourceDetail', ResourceDetail, detail(carsRelation({ sort: { field: 'mileage', direction: 'desc', label: 'Mileage', default: false, default_field: 'mileage', default_direction: 'asc' } })));
    card = screen.getByRole('region', { name: 'Cars' });
    expect(within(card).getByRole('columnheader', { name: 'Mileage' })).toHaveAttribute('aria-sort', 'descending');
    await userEvent.click(within(card).getByRole('button', { name: 'Mileage' }));
    expect(reloadData(reload)).toHaveProperty('cars_sort', undefined);
    expect(reloadData(reload)).toHaveProperty('cars_direction', undefined);
});
