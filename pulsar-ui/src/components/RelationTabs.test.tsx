import { router } from '@inertiajs/react';
import { act, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import ResourceDetail from '@/pages/Panel/ResourceDetail';
import type { FieldDescriptor, RelationIndex, ResourceDetailProps, ResourceIndexProps } from '@/protocol';
import { example, renderPage } from '@/test/renderPage';

afterEach(() => {
    vi.restoreAllMocks();
    window.localStorage.clear();
});

const reservations: FieldDescriptor = {
    attribute: 'reservations',
    label: 'Reservations',
    component: 'has_many',
    required: false,
    sortable: false,
    resource: 'reservations',
    visibility: { index: false, detail: true, form: false },
    collapsed: false,
    tab: 'Bookings',
};

const unavailabilities: FieldDescriptor = {
    ...reservations,
    attribute: 'unavailabilities',
    label: 'Unavailabilities',
    component: 'morph_many',
    resource: 'unavailabilities',
};

function relation(total: number): RelationIndex {
    const index = example<ResourceIndexProps>('Panel/ResourceIndex');

    return {
        resource: index.resource,
        fields: index.fields,
        rows: index.rows,
        pagination: { page: 1, per_page: 10, total, last_page: 1 },
        search: '',
        sort: { field: 'id', direction: 'desc', label: 'Newest first', default: true, default_field: 'id', default_direction: 'desc' },
        create_href: null,
    };
}

function detail(relations: Record<string, RelationIndex> = {}): ResourceDetailProps {
    const props = example<ResourceDetailProps>('Panel/ResourceDetail');

    const fields = props.fields.filter((field) => field.attribute !== 'reservations');

    return { ...props, fields: [...fields, reservations, unavailabilities], relations };
}

test('cards sharing a tab render as one card with a tab each', () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, detail({ reservations: relation(7) }));

    const card = screen.getByRole('region', { name: 'Bookings' });
    const tabs = within(card).getAllByRole('tab');
    expect(tabs.map((tab) => tab.textContent)).toEqual(['Reservations 7', 'Unavailabilities']);
    expect(tabs[0]).toHaveAttribute('aria-selected', 'true');
    expect(screen.queryByRole('region', { name: 'Reservations' })).not.toBeInTheDocument();
});

test('choosing a tab without data reloads only that relation and remembers it', async () => {
    const reload = vi.spyOn(router, 'reload').mockImplementation(() => undefined as never);
    renderPage('Panel/ResourceDetail', ResourceDetail, detail({ reservations: relation(7) }));

    await userEvent.click(screen.getByRole('tab', { name: 'Unavailabilities' }));

    expect(reload).toHaveBeenCalledTimes(1);
    expect(reload).toHaveBeenCalledWith(expect.objectContaining({ only: ['relations.unavailabilities'] }));
    expect(screen.getByRole('tab', { name: 'Unavailabilities' })).toHaveAttribute('aria-selected', 'true');
    expect(window.localStorage.getItem('pulsar:tabs:cars:Bookings')).toBe('unavailabilities');
});

test('a remembered tab is chosen and loaded on the first visit', () => {
    window.localStorage.setItem('pulsar:tabs:cars:Bookings', 'unavailabilities');
    const reload = vi.spyOn(router, 'reload').mockImplementation(() => undefined as never);

    renderPage('Panel/ResourceDetail', ResourceDetail, detail());

    expect(screen.getByRole('tab', { name: 'Unavailabilities' })).toHaveAttribute('aria-selected', 'true');
    expect(reload).toHaveBeenCalledTimes(1);
    expect(reload).toHaveBeenCalledWith(expect.objectContaining({ only: ['relations.unavailabilities'] }));
});

test('the tab group collapses as one card', async () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, detail({ reservations: relation(7) }));

    await userEvent.click(screen.getByRole('button', { name: 'Bookings' }));

    expect(window.localStorage.getItem('pulsar:tab-groups:cars:Bookings')).toBe('closed');
    expect(screen.queryByRole('tabpanel')).not.toBeInTheDocument();
});

test('the chosen tab stays chosen when the page sends fresh field descriptors', async () => {
    const props = detail({ reservations: relation(7) });
    renderPage('Panel/ResourceDetail', ResourceDetail, props);
    const reload = vi.spyOn(router, 'reload').mockImplementation(() => undefined as never);

    await act(async () => {
        router.replaceProp('fields', props.fields.map((field) => ({ ...field })));
    });

    const [reservationsTab] = within(screen.getByRole('region', { name: 'Bookings' })).getAllByRole('tab');
    expect(reservationsTab).toHaveAttribute('aria-selected', 'true');
    expect(reload).not.toHaveBeenCalled();
});

test('the first tab loads when the card opens, like any other tab', () => {
    const reload = vi.spyOn(router, 'reload').mockImplementation(() => undefined as never);

    renderPage('Panel/ResourceDetail', ResourceDetail, detail());

    expect(reload).toHaveBeenCalledTimes(1);
    expect(reload).toHaveBeenCalledWith(expect.objectContaining({ only: ['relations.reservations'] }));
});

test('a tab group and a card of the same name keep their own open state', () => {
    window.localStorage.setItem('pulsar:relations:cars:Bookings', 'closed');
    const oldBookings: FieldDescriptor = { ...reservations, attribute: 'Bookings', label: 'Old bookings', tab: null };
    const props = detail({ reservations: relation(7) });

    renderPage('Panel/ResourceDetail', ResourceDetail, { ...props, fields: [...props.fields, oldBookings] });

    expect(within(screen.getByRole('region', { name: 'Bookings' })).getByRole('tabpanel')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Old bookings' })).toHaveAttribute('aria-expanded', 'false');
});

test('a tab counts with thousands separators', () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, detail({ reservations: { ...relation(2674) } }));

    expect(screen.getAllByRole('tab').map((tab) => tab.textContent)[0]).toBe('Reservations 2,674');
});
