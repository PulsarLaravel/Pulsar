import { router } from '@inertiajs/react';
import { act, fireEvent, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import ResourceDetail from '@/pages/Panel/ResourceDetail';
import type { FieldDescriptor, RelationIndex, ResourceDetailProps, ResourceFormProps, ResourceIndexProps } from '@/protocol';
import { example, renderPage } from '@/test/renderPage';

afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
    window.localStorage.clear();
});

const createHref = '/admin/resources/cars/new?via=locations&via_id=1';

const carsField: FieldDescriptor = {
    attribute: 'cars',
    label: 'Cars',
    component: 'has_many',
    required: false,
    sortable: false,
    resource: 'cars',
    visibility: { index: false, detail: true, form: false },
    collapsed: false,
    tab: null,
};

function detail(): ResourceDetailProps {
    const props = example<ResourceDetailProps>('Panel/ResourceDetail');
    const index = example<ResourceIndexProps>('Panel/ResourceIndex');
    const cars: RelationIndex = {
        resource: index.resource,
        fields: index.fields,
        rows: index.rows,
        pagination: { page: 1, per_page: 10, total: 1, last_page: 1 },
        search: '',
        sort: { field: 'id', direction: 'desc', label: 'Newest first', default: true, default_field: 'id', default_direction: 'desc' },
        create_href: createHref,
    };

    return { ...props, fields: [...props.fields, carsField], relations: { cars } };
}

function createPage(): ResourceFormProps {
    const form = example<ResourceFormProps>('Panel/ResourceForm');

    return {
        ...form,
        mode: 'create',
        values: { location_id: 1 },
        action: { method: 'post', url: '/admin/resources/cars' },
        fields: form.fields.map((field) => field.attribute === 'location_id'
            ? { ...field, locked: true }
            : field),
    };
}

function stubFetch() {
    const fetch = vi.fn(async () => new Response(JSON.stringify({ component: 'Panel/ResourceForm', props: createPage() }), {
        status: 200,
        headers: { 'Content-Type': 'application/json' },
    }));
    vi.stubGlobal('fetch', fetch);

    return fetch;
}

async function openDialog() {
    await userEvent.click(screen.getByRole('link', { name: 'Create car' }));

    return screen.findByRole('dialog', { name: 'Create car' });
}

test('create opens the create form in a dialog with the parent locked', async () => {
    const fetch = stubFetch();
    renderPage('Panel/ResourceDetail', ResourceDetail, detail());

    const dialog = await openDialog();

    expect(fetch).toHaveBeenCalledWith(createHref, expect.objectContaining({
        headers: expect.objectContaining({ 'X-Inertia': 'true', 'X-Inertia-Version': 'test' }),
    }));
    expect(await within(dialog).findByLabelText('VIN')).toBeInTheDocument();
    expect(within(dialog).queryByRole('combobox', { name: 'Location' })).not.toBeInTheDocument();
});

test('saving posts back to this page', async () => {
    stubFetch();
    const { visits } = renderPage('Panel/ResourceDetail', ResourceDetail, detail());
    const dialog = await openDialog();
    await within(dialog).findByLabelText('VIN');

    await userEvent.click(within(dialog).getByRole('button', { name: 'Create Car' }));

    expect(visits).toHaveBeenCalledWith('/admin/resources/cars?return=%2Fadmin', expect.objectContaining({ method: 'post' }));
    expect(visits.mock.calls.at(-1)?.[1]?.data).toEqual(expect.objectContaining({ location_id: 1 }));
});

test('validation errors keep the dialog open', async () => {
    stubFetch();
    const { visits } = renderPage('Panel/ResourceDetail', ResourceDetail, detail());
    const dialog = await openDialog();
    await within(dialog).findByLabelText('VIN');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Create Car' }));

    act(() => visits.mock.calls.at(-1)?.[1]?.onError?.({ vin: 'The vin field is required.' }));

    expect(await within(screen.getByRole('dialog', { name: 'Create car' })).findByText('The vin field is required.')).toBeInTheDocument();
});

test('a successful save closes the dialog', async () => {
    stubFetch();
    const { visits } = renderPage('Panel/ResourceDetail', ResourceDetail, detail());
    const dialog = await openDialog();
    await within(dialog).findByLabelText('VIN');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Create Car' }));

    await act(async () => {
        await visits.mock.calls.at(-1)?.[1]?.onSuccess?.({} as never);
    });

    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
});

test('a modified click opens the full page instead', () => {
    const fetch = stubFetch();
    renderPage('Panel/ResourceDetail', ResourceDetail, detail());

    const link = screen.getByRole('link', { name: 'Create car' });
    link.addEventListener('click', (event) => event.preventDefault());
    fireEvent.click(link, { metaKey: true });

    expect(fetch).not.toHaveBeenCalled();
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
});

test('the dialog and the rows stay while the page reloads its relations', async () => {
    stubFetch();
    renderPage('Panel/ResourceDetail', ResourceDetail, detail());
    const dialog = await openDialog();
    await within(dialog).findByLabelText('VIN');

    await act(async () => {
        router.replaceProp('relations', {});
    });

    expect(screen.getByRole('dialog', { name: 'Create car' })).toBeInTheDocument();
    expect(within(screen.getByRole('region', { name: 'Cars', hidden: true })).getByRole('table', { hidden: true })).toBeInTheDocument();
});

test('rows kept for one record are dropped when the page shows another', async () => {
    const reload = vi.spyOn(router, 'reload').mockImplementation(() => undefined as never);
    const props = detail();
    renderPage('Panel/ResourceDetail', ResourceDetail, props);

    await act(async () => {
        router.replace({ props: (current) => ({ ...current, record: { ...props.record, id: 2 }, relations: {} }), preserveState: true });
    });

    expect(within(screen.getByRole('region', { name: 'Cars' })).queryByRole('table')).not.toBeInTheDocument();
    expect(reload).not.toHaveBeenCalled();
});

test('saving returns to the card page and search the user was on', async () => {
    stubFetch();
    const { visits } = renderPage('Panel/ResourceDetail', ResourceDetail, detail(), {}, '/admin/resources/locations/1?cars_page=2&cars_search=bmw');
    const dialog = await openDialog();
    await within(dialog).findByLabelText('VIN');

    await userEvent.click(within(dialog).getByRole('button', { name: 'Create Car' }));

    const back = encodeURIComponent('/admin/resources/locations/1?cars_page=2&cars_search=bmw');
    expect(visits).toHaveBeenCalledWith(`/admin/resources/cars?return=${back}`, expect.objectContaining({ method: 'post' }));
});
