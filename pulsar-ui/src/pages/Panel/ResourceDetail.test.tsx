import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import type { ResourceDetailProps } from '@/protocol';
import { example, renderPage } from '@/test/renderPage';

import ResourceDetail from './ResourceDetail';

afterEach(() => {
    vi.restoreAllMocks();
    window.localStorage.clear();
});

const props = () => example<ResourceDetailProps>('Panel/ResourceDetail');

test('shows each label with its value', () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, props());

    expect(screen.getByText('VIN')).toBeInTheDocument();
    expect(screen.getByText('WDDUG8FB1LA000001')).toBeInTheDocument();
    expect(screen.getByText('Gas')).toBeInTheDocument();
});

test('the heading is the record title', () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, props());

    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('2026 Mercedes-Benz S-Class · FLT-0001');
});

test('badge and color fields render with their own components', () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, props());

    expect(screen.getByText('Available')).toHaveAttribute('data-variant', 'success');
    expect(screen.getByTestId('swatch')).toBeInTheDocument();
});

test('timestamps are shown localized, not raw', () => {
    const { container } = renderPage('Panel/ResourceDetail', ResourceDetail, props());

    const updated = container.querySelector('time[datetime="2026-12-04T09:00:00Z"]');
    expect(updated).not.toBeNull();
    expect(updated?.textContent).not.toBe('2026-12-04T09:00:00Z');
    expect(updated?.textContent).toMatch(/2026/);
});

test('delete asks for confirmation, then deletes the record', async () => {
    const allowed = props();
    allowed.record.can.delete = true;
    const { visits } = renderPage('Panel/ResourceDetail', ResourceDetail, allowed);

    await userEvent.click(screen.getByRole('button', { name: 'Delete' }));
    expect(visits).not.toHaveBeenCalled();
    expect(screen.getByRole('alertdialog')).toHaveTextContent('Delete this car?');

    await userEvent.click(screen.getByRole('button', { name: 'Delete car' }));
    expect(visits).toHaveBeenCalledWith('/admin/resources/cars/1', expect.objectContaining({ method: 'delete' }));
});

function recordEditLinks(id: number) {
    return screen
        .queryAllByRole('link', { name: 'Edit' })
        .filter((link) => link.getAttribute('href') === `/admin/resources/cars/${id}/edit`);
}

test('delete and edit are hidden when not allowed, and shown when allowed', () => {
    const allowed = props();
    allowed.record.can.update = true;
    const { unmount } = renderPage('Panel/ResourceDetail', ResourceDetail, allowed);
    expect(recordEditLinks(allowed.record.id)).toHaveLength(1);
    unmount();

    const denied = props();
    denied.record.can.update = false;
    renderPage('Panel/ResourceDetail', ResourceDetail, denied);

    expect(screen.queryByRole('button', { name: 'Delete' })).not.toBeInTheDocument();
    expect(recordEditLinks(denied.record.id)).toHaveLength(0);
});

test('details collapse, and the page remembers it for the resource', async () => {
    const props = example<ResourceDetailProps>('Panel/ResourceDetail');
    const { unmount } = renderPage('Panel/ResourceDetail', ResourceDetail, props);
    const details = screen.getByRole('region', { name: `${props.resource.singular_label} details` });

    await userEvent.click(within(details).getByRole('button', { name: 'Details' }));

    expect(within(details).getByRole('button', { name: 'Details' })).toHaveAttribute('aria-expanded', 'false');
    expect(within(details).queryByRole('term')).not.toBeInTheDocument();
    expect(window.localStorage.getItem(`pulsar:details:${props.resource.key}`)).toBe('closed');

    unmount();
    renderPage('Panel/ResourceDetail', ResourceDetail, props);

    expect(screen.getByRole('button', { name: 'Details' })).toHaveAttribute('aria-expanded', 'false');
});
