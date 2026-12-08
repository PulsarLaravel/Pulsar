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
        sort: null,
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
