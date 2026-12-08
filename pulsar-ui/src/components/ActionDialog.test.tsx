import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import ResourceDetail from '@/pages/Panel/ResourceDetail';
import type { ResourceDetailProps } from '@/protocol';
import { archive, cancel, checkIn, checkOut } from '@/test/actions';
import { example, renderPage } from '@/test/renderPage';

afterEach(() => vi.restoreAllMocks());

function props(): ResourceDetailProps {
    const detail = example<ResourceDetailProps>('Panel/ResourceDetail');
    detail.actions = [checkOut, checkIn, cancel, archive];
    detail.record.can.actions = ['check-out', 'cancel', 'archive'];

    return detail;
}

test('the detail page offers only the actions the record can run', () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, props());

    expect(screen.getByRole('button', { name: 'Check out' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Cancel' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Check in' })).not.toBeInTheDocument();
});

test('an action with fields opens a form and posts the record id with the typed values', async () => {
    const { visits } = renderPage('Panel/ResourceDetail', ResourceDetail, props());

    await userEvent.click(screen.getByRole('button', { name: 'Check out' }));
    const dialog = screen.getByRole('alertdialog');
    await userEvent.type(within(dialog).getByLabelText(/Odometer/), '12000');
    await userEvent.type(within(dialog).getByLabelText(/Fuel/), '80');
    await userEvent.type(within(dialog).getByLabelText(/Notes/), 'Clean');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Check out' }));

    expect(visits).toHaveBeenCalledWith('/admin/resources/cars/actions/check-out', expect.objectContaining({ method: 'post' }));
    expect(visits.mock.calls[0][1]?.data).toEqual({ ids: [1], odometer: 12000, fuel: 80, notes: 'Clean' });
});

test('server errors show under their field', async () => {
    const failed = { ...props(), errors: { odometer: "The odometer can't read less than the car's recorded mileage (8250)." } };
    renderPage('Panel/ResourceDetail', ResourceDetail, failed);

    await userEvent.click(screen.getByRole('button', { name: 'Check out' }));

    expect(within(screen.getByRole('alertdialog')).getByText(/can't read less than/)).toBeInTheDocument();
});

test('an action without fields or a confirmation runs straight away', async () => {
    const { visits } = renderPage('Panel/ResourceDetail', ResourceDetail, props());

    await userEvent.click(screen.getByRole('button', { name: 'Archive' }));

    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
    expect(visits).toHaveBeenCalledWith('/admin/resources/cars/actions/archive', expect.objectContaining({ method: 'post' }));
    expect(visits.mock.calls[0][1]?.data).toEqual({ ids: [1] });
});

test('a confirmed action asks first', async () => {
    const { visits } = renderPage('Panel/ResourceDetail', ResourceDetail, props());

    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    const dialog = screen.getByRole('alertdialog');
    expect(dialog).toHaveTextContent('Cancel the selected reservations?');
    expect(visits).not.toHaveBeenCalled();

    await userEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }));
    expect(visits).toHaveBeenCalledWith('/admin/resources/cars/actions/cancel', expect.objectContaining({ method: 'post' }));
});

test('destructive actions look destructive', () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, props());

    expect(screen.getByRole('button', { name: 'Cancel' }).className).toContain('bg-destructive');
    expect(screen.getByRole('button', { name: 'Check out' }).className).not.toContain('bg-destructive');
});

test('an action with a media field uploads to its own url and posts the upload references', async () => {
    const fetched = vi.fn().mockResolvedValue(new Response(JSON.stringify({ token: 't7', name: 'scratch.png', size: 10, mime_type: 'image/png' }), { status: 200 }));
    vi.stubGlobal('fetch', fetched);
    const withPhotos = props();
    withPhotos.actions = [
        {
            ...checkOut,
            fields: [
                ...checkOut.fields,
                {
                    attribute: 'damage_photos',
                    label: 'Damage photos',
                    component: 'images',
                    required: false,
                    sortable: false,
                    visibility: { index: false, detail: false, form: true },
                    accept: ['image/png'],
                    max_size: 10485760,
                    max_files: 10,
                    upload_url: '/admin/uploads/cars/actions/check-out/damage_photos',
                },
            ],
        },
    ];
    const { visits } = renderPage('Panel/ResourceDetail', ResourceDetail, withPhotos);

    await userEvent.click(screen.getByRole('button', { name: 'Check out' }));
    const dialog = screen.getByRole('alertdialog');
    await userEvent.type(within(dialog).getByLabelText(/Odometer/), '12000');
    await userEvent.type(within(dialog).getByLabelText(/Fuel/), '80');
    await userEvent.upload(within(dialog).getByLabelText('Damage photos'), new File(['png'], 'scratch.png', { type: 'image/png' }));
    await within(dialog).findByText('scratch.png');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Check out' }));

    expect(fetched.mock.calls[0][0]).toBe('/admin/uploads/cars/actions/check-out/damage_photos');
    expect(visits.mock.calls[0][1]?.data).toEqual(expect.objectContaining({ ids: [1], damage_photos: [{ upload: 't7' }] }));
});
