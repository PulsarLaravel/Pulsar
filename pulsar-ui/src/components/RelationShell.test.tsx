import { router } from '@inertiajs/react';
import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import ResourceDetail from '@/pages/Panel/ResourceDetail';
import type { FieldDescriptor, RelationIndex, ResourceDetailProps, ResourceIndexProps } from '@/protocol';
import { example, renderPage } from '@/test/renderPage';

afterEach(() => {
    vi.restoreAllMocks();
    window.localStorage.clear();
});

const activityField: FieldDescriptor = {
    attribute: 'activity',
    label: 'Activity',
    component: 'morph_many',
    required: false,
    sortable: false,
    resource: 'activity',
    visibility: { index: false, detail: true, form: false },
    collapsed: true,
    tab: null,
};

const carsField: FieldDescriptor = { ...activityField, attribute: 'cars', label: 'Cars', component: 'has_many', resource: 'cars', collapsed: false };

function relation(): RelationIndex {
    const index = example<ResourceIndexProps>('Panel/ResourceIndex');

    return {
        resource: index.resource,
        fields: index.fields,
        rows: index.rows,
        pagination: { page: 1, per_page: 10, total: 4, last_page: 1 },
        search: '',
        sort: { field: 'id', direction: 'desc', label: 'Newest first', default: true, default_field: 'id', default_direction: 'desc' },
        create_href: null,
    };
}

function detail(fields: FieldDescriptor[], relations: Record<string, RelationIndex> = {}): ResourceDetailProps {
    const props = example<ResourceDetailProps>('Panel/ResourceDetail');

    return { ...props, fields: [...props.fields, ...fields], relations };
}

test('a collapsed card shows its heading without loading', () => {
    const reload = vi.spyOn(router, 'reload').mockImplementation(() => undefined as never);
    renderPage('Panel/ResourceDetail', ResourceDetail, detail([activityField]));

    const card = screen.getByRole('region', { name: 'Activity' });
    expect(within(card).getByRole('button', { name: 'Activity' })).toHaveAttribute('aria-expanded', 'false');
    expect(within(card).queryByRole('status')).not.toBeInTheDocument();
    expect(reload).not.toHaveBeenCalled();
});

test('opening a collapsed card loads only its relation, once', async () => {
    const reload = vi.spyOn(router, 'reload').mockImplementation(() => undefined as never);
    renderPage('Panel/ResourceDetail', ResourceDetail, detail([activityField]));

    const toggle = screen.getByRole('button', { name: 'Activity' });
    await userEvent.click(toggle);
    await userEvent.click(toggle);
    await userEvent.click(toggle);

    expect(reload).toHaveBeenCalledTimes(1);
    expect(reload).toHaveBeenCalledWith(expect.objectContaining({ only: ['relations.activity'] }));
    expect(window.localStorage.getItem('pulsar:relations:cars:activity')).toBe('open');
});

test('collapsing a card remembers it', async () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, detail([carsField], { cars: relation() }));

    await userEvent.click(screen.getByRole('button', { name: 'Cars' }));

    expect(window.localStorage.getItem('pulsar:relations:cars:cars')).toBe('closed');
    expect(screen.getByRole('button', { name: 'Cars' })).toHaveAttribute('aria-expanded', 'false');
    expect(within(screen.getByRole('region', { name: 'Cars' })).queryByRole('table')).not.toBeInTheDocument();
});

test('a card stored open loads itself on the first visit', () => {
    window.localStorage.setItem('pulsar:relations:cars:activity', 'open');
    const reload = vi.spyOn(router, 'reload').mockImplementation(() => undefined as never);

    renderPage('Panel/ResourceDetail', ResourceDetail, detail([activityField]));

    expect(reload).toHaveBeenCalledTimes(1);
    expect(reload).toHaveBeenCalledWith(expect.objectContaining({ only: ['relations.activity'] }));
    expect(screen.getByRole('status', { name: 'Loading activity' })).toBeInTheDocument();
});

test('a deferred card waits for the page to load it', () => {
    const reload = vi.spyOn(router, 'reload').mockImplementation(() => undefined as never);

    renderPage('Panel/ResourceDetail', ResourceDetail, detail([carsField]));

    expect(reload).not.toHaveBeenCalled();
    expect(screen.getByRole('status', { name: 'Loading cars' })).toBeInTheDocument();
});

test('a loaded card shows its count', () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, detail([carsField], { cars: relation() }));

    expect(within(screen.getByRole('region', { name: 'Cars' })).getByText('4')).toBeInTheDocument();
});
