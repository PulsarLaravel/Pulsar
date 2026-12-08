import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import type { ResourceFormProps } from '@/protocol';
import { example, renderPage } from '@/test/renderPage';

import ResourceForm from './ResourceForm';

afterEach(() => vi.restoreAllMocks());

const props = () => example<ResourceFormProps>('Panel/ResourceForm');

test('edit mode prefills values and submits a put to the action url', async () => {
    const { visits } = renderPage('Panel/ResourceForm', ResourceForm, props());

    expect(screen.getByLabelText('VIN')).toHaveValue('WDDUG8FB1LA000001');
    await userEvent.click(screen.getByRole('button', { name: 'Update Car' }));

    expect(visits).toHaveBeenCalledWith('/admin/resources/cars/1', expect.objectContaining({ method: 'put' }));
    expect(visits.mock.calls[0][1]?.data).toEqual(
        expect.objectContaining({ mileage: 8250, location_id: 1, fuel_type: 'gas', vin: 'WDDUG8FB1LA000001' }),
    );
});

test('create mode posts to the action url', async () => {
    const create: ResourceFormProps = { ...props(), mode: 'create', values: {}, action: { method: 'post', url: '/admin/resources/cars' } };
    const { visits } = renderPage('Panel/ResourceForm', ResourceForm, create);

    await userEvent.click(screen.getByRole('button', { name: 'Create Car' }));

    expect(visits).toHaveBeenCalledWith('/admin/resources/cars', expect.objectContaining({ method: 'post' }));
});

test('a server error shows under its input', () => {
    renderPage('Panel/ResourceForm', ResourceForm, { ...props(), errors: { vin: 'The vin has already been taken.' } });

    expect(screen.getByLabelText('VIN')).toHaveAttribute('aria-invalid', 'true');
    expect(screen.getByText('The vin has already been taken.')).toBeInTheDocument();
});

test('select fields list their options', () => {
    renderPage('Panel/ResourceForm', ResourceForm, props());

    const options = Array.from((screen.getByLabelText('Fuel type') as HTMLSelectElement).options).map((option) => option.text);
    expect(options).toEqual(expect.arrayContaining(['Gas', 'Diesel', 'Hybrid', 'EV']));
    expect(screen.getByLabelText('Location')).toHaveValue('1');
});

test('read-only fields are not in the form', () => {
    renderPage('Panel/ResourceForm', ResourceForm, props());

    expect(screen.queryByLabelText('Updated')).not.toBeInTheDocument();
    expect(screen.queryByLabelText('Status')).not.toBeInTheDocument();
});

test('a checklist submits the ticked values as an array', async () => {
    const checklist = {
        attribute: 'tags',
        label: 'Tags',
        component: 'checklist' as const,
        required: false,
        sortable: true,
        options: [
            { value: 'airport', label: 'Airport', group: 'Service' },
            { value: 'net-30', label: 'Net 30', group: 'Billing' },
            { value: 'vip', label: 'VIP', group: 'Billing' },
        ],
        visibility: { index: false, detail: true, form: true },
    };
    const base = props();
    const { visits } = renderPage('Panel/ResourceForm', ResourceForm, {
        ...base,
        fields: [...base.fields, checklist],
        values: { ...base.values, tags: ['airport'] },
    });

    await userEvent.click(screen.getByRole('checkbox', { name: 'Airport' }));
    await userEvent.click(within(screen.getByRole('group', { name: 'Billing' })).getByRole('button', { name: 'Select all' }));
    await userEvent.click(screen.getByRole('button', { name: 'Update Car' }));

    expect(visits.mock.calls[0][1]?.data).toEqual(expect.objectContaining({ tags: ['net-30', 'vip'] }));
});
