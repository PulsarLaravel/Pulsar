import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import type { FieldDescriptor, MediaItem } from '@/protocol';

import { FileField, ImageField, ImagesField } from './MediaFields';

afterEach(() => {
    vi.unstubAllGlobals();
});

const logo: FieldDescriptor = {
    attribute: 'logo',
    label: 'Logo',
    component: 'image',
    required: false,
    sortable: false,
    accept: ['image/png', 'image/jpeg'],
    max_size: 1048576,
    upload_url: '/admin/uploads/companies/logo',
    visibility: { index: true, detail: true, form: true },
};

const photos: FieldDescriptor = { ...logo, attribute: 'photos', label: 'Photos', component: 'images', max_files: 10, upload_url: '/admin/uploads/cars/photos' };

const registration: FieldDescriptor = {
    ...logo,
    attribute: 'registration',
    label: 'Registration',
    component: 'file',
    accept: ['application/pdf'],
    upload_url: '/admin/uploads/cars/registration',
};

function item(id: number, name: string, thumbnail: boolean): MediaItem {
    return {
        id,
        name,
        size: 2048,
        mime_type: thumbnail
            ? 'image/png'
            : 'application/pdf',
        url: `/admin/resources/cars/1/media/${id}`,
        thumbnail_url: thumbnail
            ? `/admin/resources/cars/1/media/${id}/thumb`
            : null,
    };
}

function submitted(container: HTMLElement, name: string) {
    const input = container.querySelector<HTMLInputElement>(`input[type="hidden"][name="${name}"]`);

    return JSON.parse(input?.value ?? 'null');
}

function stagedResponse(token: string, name: string) {
    return new Response(JSON.stringify({ token, name, size: 10, mime_type: 'image/png' }), { status: 200 });
}

test('an image shows its thumbnail linked to the file', () => {
    render(<ImageField.Detail field={logo} value={[item(3, 'acme.png', true)]} />);

    const image = screen.getByRole('img', { name: 'acme.png' });
    expect(image).toHaveAttribute('src', '/admin/resources/cars/1/media/3/thumb');
    expect(image.closest('a')).toHaveAttribute('href', '/admin/resources/cars/1/media/3');
});

test('an empty media value shows the empty mark', () => {
    render(<ImagesField.Detail field={photos} value={[]} />);

    expect(screen.getByText('—')).toBeInTheDocument();
});

test('images show every thumbnail', () => {
    render(<ImagesField.Detail field={photos} value={[item(1, 'front.jpg', true), item(2, 'back.jpg', true)]} />);

    expect(screen.getAllByRole('img')).toHaveLength(2);
});

test('a file shows a download link with its size', () => {
    render(<FileField.Detail field={registration} value={[item(4, 'registration.pdf', false)]} />);

    expect(screen.getByRole('link', { name: 'registration.pdf' })).toHaveAttribute('href', '/admin/resources/cars/1/media/4');
    expect(screen.getByText('2.0 KB')).toBeInTheDocument();
});

test('the images form keeps existing items, appends uploads and removes', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(stagedResponse('t9', 'side.png')));
    const { container } = render(<ImagesField.Form field={photos} value={[item(1, 'front.jpg', true)]} name="photos" />);

    await userEvent.upload(screen.getByLabelText('Photos'), new File(['png'], 'side.png', { type: 'image/png' }));

    await waitFor(() => expect(submitted(container, 'photos')).toEqual([{ id: 1 }, { upload: 't9' }]));
    expect(screen.getByLabelText('Photos')).toHaveAttribute('accept', 'image/png,image/jpeg');

    await userEvent.click(screen.getByRole('button', { name: 'Remove front.jpg' }));

    expect(submitted(container, 'photos')).toEqual([{ upload: 't9' }]);
});

test('a new upload replaces a single image', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(stagedResponse('t2', 'new.png')));
    const { container } = render(<ImageField.Form field={logo} value={[item(3, 'acme.png', true)]} name="logo" />);

    await userEvent.upload(screen.getByLabelText('Logo'), new File(['png'], 'new.png', { type: 'image/png' }));

    await waitFor(() => expect(submitted(container, 'logo')).toEqual([{ upload: 't2' }]));
    expect(screen.getByText('new.png')).toBeInTheDocument();
});

test('an upload error shows beside the field and keeps the items', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(
        new Response(JSON.stringify({ errors: { file: 'The file field must be a file of type: pdf.' } }), { status: 422 }),
    ));
    const { container } = render(<FileField.Form field={registration} value={[item(4, 'registration.pdf', false)]} name="registration" />);

    await userEvent.upload(screen.getByLabelText('Registration'), new File(['png'], 'photo.png', { type: 'application/pdf' }));

    expect(await screen.findByText('The file field must be a file of type: pdf.')).toBeInTheDocument();
    expect(submitted(container, 'registration')).toEqual([{ id: 4 }]);
});
