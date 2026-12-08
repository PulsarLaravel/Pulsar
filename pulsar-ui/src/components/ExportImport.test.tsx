import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import ResourceIndex from '@/pages/Panel/ResourceIndex';
import type { ResourceIndexProps } from '@/protocol';
import { example, renderPage } from '@/test/renderPage';

afterEach(() => vi.restoreAllMocks());

function props(overrides: Partial<ResourceIndexProps> = {}): ResourceIndexProps {
    return {
        ...example<ResourceIndexProps>('Panel/ResourceIndex'),
        export_url: '/admin/resources/cars/export',
        import_url: '/admin/resources/cars/import',
        ...overrides,
    };
}

test('without the integration there is no export menu or import button', () => {
    renderPage('Panel/ResourceIndex', ResourceIndex, props({ export_url: null, import_url: null }));

    expect(screen.queryByRole('button', { name: 'Export' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Import' })).not.toBeInTheDocument();
});

test('the export links carry the current search and filters', async () => {
    const searched = props({ search: 'Volvo' });
    searched.filters = searched.filters.map((filter) => filter.kind === 'select'
        ? { ...filter, value: filter.options[0]?.value ?? null }
        : filter);
    const chosen = searched.filters.find((filter) => filter.kind === 'select' && filter.value !== null);
    renderPage('Panel/ResourceIndex', ResourceIndex, searched);

    await userEvent.click(screen.getByRole('button', { name: 'Export' }));

    const csv = screen.getByRole('link', { name: 'CSV' }).getAttribute('href') ?? '';
    const excel = screen.getByRole('link', { name: 'Excel' }).getAttribute('href') ?? '';
    expect(csv.startsWith('/admin/resources/cars/export/csv?')).toBe(true);
    expect(excel.startsWith('/admin/resources/cars/export/xlsx?')).toBe(true);
    expect(new URL(csv, 'http://panel.test').searchParams.get('search')).toBe('Volvo');
    if (chosen) {
        expect(new URL(csv, 'http://panel.test').searchParams.get(`filter_${chosen.key}`)).toBe(String(chosen.value));
    }
});

test.each([
    ['the default order sends no sort, since the server applies it', { field: 'mileage', direction: 'desc' as const, label: 'Mileage', default: true, default_field: 'mileage', default_direction: 'desc' as const }, null, null],
    ['a chosen order sends its sort and direction', { field: 'mileage', direction: 'desc' as const, label: 'Mileage', default: false, default_field: 'id', default_direction: 'desc' as const }, 'mileage', 'desc'],
])('%s', async (_name, sort, field, direction) => {
    renderPage('Panel/ResourceIndex', ResourceIndex, props({ search: '', sort }));

    await userEvent.click(screen.getByRole('button', { name: 'Export' }));

    const params = new URL(screen.getByRole('link', { name: 'CSV' }).getAttribute('href') ?? '', 'http://panel.test').searchParams;
    expect(params.get('sort')).toBe(field);
    expect(params.get('direction')).toBe(direction);
});

test('a user who may not import sees only the export menu', () => {
    renderPage('Panel/ResourceIndex', ResourceIndex, props({ import_url: null }));

    expect(screen.getByRole('button', { name: 'Export' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Import' })).not.toBeInTheDocument();
});

test('importing posts the chosen file as a form', async () => {
    const { visits } = renderPage('Panel/ResourceIndex', ResourceIndex, props());
    const file = new File(['vin,make\n'], 'cars.csv', { type: 'text/csv' });

    await userEvent.click(screen.getByRole('button', { name: 'Import' }));
    const dialog = screen.getByRole('alertdialog');
    await userEvent.upload(within(dialog).getByLabelText('File'), file);
    await userEvent.click(within(dialog).getByRole('button', { name: 'Import' }));

    expect(visits).toHaveBeenCalledWith('/admin/resources/cars/import', expect.objectContaining({ method: 'post', forceFormData: true }));
    expect(visits.mock.calls[0][1]?.data).toEqual({ file });
});

test('import problems show as a list', async () => {
    const failed = { ...props(), errors: { import: 'Row 2: The vin field is required.\nRow 4: This action is unauthorized.' } };
    renderPage('Panel/ResourceIndex', ResourceIndex, failed);

    await userEvent.click(screen.getByRole('button', { name: 'Import' }));

    const problems = within(screen.getByRole('alertdialog')).getAllByRole('listitem').map((item) => item.textContent);
    expect(problems).toEqual(['Row 2: The vin field is required.', 'Row 4: This action is unauthorized.']);
});

test('the export links carry the current sort', async () => {
    renderPage('Panel/ResourceIndex', ResourceIndex, props({ search: '', sort: { field: 'mileage', direction: 'desc', label: 'Chosen', default: false, default_field: 'id', default_direction: 'desc' } }));

    await userEvent.click(screen.getByRole('button', { name: 'Export' }));

    expect(screen.getByRole('link', { name: 'CSV' })).toHaveAttribute('href', expect.stringContaining('sort=mileage&direction=desc'));
});
