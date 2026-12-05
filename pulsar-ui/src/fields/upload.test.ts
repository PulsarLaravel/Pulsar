import { afterEach, expect, test, vi } from 'vitest';

import { formatSize, upload } from './upload';

afterEach(() => {
    vi.unstubAllGlobals();
    document.cookie = 'XSRF-TOKEN=; expires=Thu, 01 Jan 1970 00:00:00 GMT';
});

test('upload posts the file with the xsrf token and resolves the staged file', async () => {
    document.cookie = 'XSRF-TOKEN=abc%3D%3D';
    const fetched = vi.fn().mockResolvedValue(
        new Response(JSON.stringify({ token: 't1', name: 'logo.png', size: 12, mime_type: 'image/png' }), { status: 200 }),
    );
    vi.stubGlobal('fetch', fetched);

    const staged = await upload('/admin/uploads/companies/logo', new File(['png'], 'logo.png'));

    expect(staged).toEqual({ token: 't1', name: 'logo.png', size: 12, mime_type: 'image/png' });
    const [url, init] = fetched.mock.calls[0];
    expect(url).toBe('/admin/uploads/companies/logo');
    expect(init.method).toBe('POST');
    expect(init.headers['X-XSRF-TOKEN']).toBe('abc==');
    expect((init.body as FormData).get('file')).toBeInstanceOf(File);
});

test('upload rejects with the server message on 422', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(
        new Response(JSON.stringify({ errors: { file: 'The file field must be a file of type: pdf.' } }), { status: 422 }),
    ));

    await expect(upload('/admin/uploads/cars/registration', new File(['x'], 'x.png')))
        .rejects.toThrow('The file field must be a file of type: pdf.');
});

test('upload rejects with a generic message on other failures', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response('nope', { status: 500 })));

    await expect(upload('/admin/uploads/cars/registration', new File(['x'], 'x.pdf')))
        .rejects.toThrow('The upload failed.');
});

test('sizes read as bytes, kilobytes or megabytes', () => {
    expect(formatSize(512)).toBe('512 B');
    expect(formatSize(2048)).toBe('2.0 KB');
    expect(formatSize(3 * 1024 * 1024)).toBe('3.0 MB');
});
