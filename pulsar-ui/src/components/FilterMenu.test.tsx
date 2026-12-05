import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';

import type { Filter } from '@/protocol';

import { FilterMenu, filterParams } from './FilterMenu';

async function openMenu(list: Filter[], onChange = vi.fn()) {
    const rendered = render(<FilterMenu filters={list} onChange={onChange} />);
    await userEvent.click(screen.getByRole('button', { name: /^Filters/ }));

    return rendered;
}

const filters = (): Filter[] => [
    {
        key: 'status',
        label: 'Status',
        kind: 'select',
        options: [
            { value: 'available', label: 'Available' },
            { value: 'maintenance', label: 'Maintenance' },
        ],
        value: null,
    },
    { key: 'location_id', label: 'Location', kind: 'select', options: [{ value: 3, label: 'Acme JFK Garage' }], value: 3 },
    { key: 'unavailable', label: 'Unavailable this week', kind: 'boolean', value: null },
    { key: 'available', label: 'Available between', kind: 'date_range', value: null },
];

test('filterParams lists only the filters that apply', () => {
    const active = filters();
    active[2] = { key: 'unavailable', label: 'Unavailable this week', kind: 'boolean', value: true };
    active[3] = { key: 'available', label: 'Available between', kind: 'date_range', value: { from: '2026-12-07', to: null } };

    expect(filterParams(active)).toEqual({
        filter_location_id: '3',
        filter_unavailable: '1',
        filter_available_from: '2026-12-07',
    });
});

test('choosing an option sends the new filter with the others', async () => {
    const onChange = vi.fn();
    await openMenu(filters(), onChange);

    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Status' }), 'Maintenance');

    expect(onChange).toHaveBeenCalledWith({ filter_location_id: '3', filter_status: 'maintenance' });
});

test('choosing Any drops the filter', async () => {
    const onChange = vi.fn();
    await openMenu(filters(), onChange);

    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Location' }), 'Any');

    expect(onChange).toHaveBeenCalledWith({});
});

test('ticking a boolean filter sends 1', async () => {
    const onChange = vi.fn();
    await openMenu(filters(), onChange);

    await userEvent.click(screen.getByRole('checkbox', { name: 'Unavailable this week' }));

    expect(onChange).toHaveBeenCalledWith({ filter_location_id: '3', filter_unavailable: '1' });
});

test('setting a from date sends the from param', async () => {
    const onChange = vi.fn();
    await openMenu(filters(), onChange);

    await userEvent.type(screen.getByLabelText('Available between from'), '2026-12-07');

    expect(onChange).toHaveBeenLastCalledWith({ filter_location_id: '3', filter_available_from: '2026-12-07' });
});

test('reset filters shows only while a filter applies, and clears them all', async () => {
    const onChange = vi.fn();
    const { unmount } = await openMenu(filters(), onChange);

    await userEvent.click(screen.getByRole('button', { name: 'Reset filters' }));
    expect(onChange).toHaveBeenCalledWith({});
    unmount();

    const idle = filters();
    idle[1] = { ...idle[1], value: null } as Filter;
    await openMenu(idle, onChange);
    expect(screen.queryByRole('button', { name: 'Reset filters' })).not.toBeInTheDocument();
});

test('the filters stay closed until the button is pressed', () => {
    render(<FilterMenu filters={filters()} onChange={vi.fn()} />);

    expect(screen.queryByRole('combobox', { name: 'Status' })).not.toBeInTheDocument();
});

test('the button counts the filters that apply', () => {
    const active = filters();
    active[2] = { key: 'unavailable', label: 'Unavailable this week', kind: 'boolean', value: true };
    active[3] = { key: 'available', label: 'Available between', kind: 'date_range', value: { from: '2026-12-07', to: '2026-12-09' } };
    render(<FilterMenu filters={active} onChange={vi.fn()} />);

    expect(screen.getByRole('button', { name: 'Filters, 3 active' })).toHaveTextContent('3');
});

test('the menu stays open while filters change', async () => {
    const onChange = vi.fn();
    await openMenu(filters(), onChange);

    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Status' }), 'Maintenance');

    expect(screen.getByRole('combobox', { name: 'Location' })).toBeInTheDocument();
});

test('no filters, no button', () => {
    const { container } = render(<FilterMenu filters={[]} onChange={vi.fn()} />);

    expect(container).toBeEmptyDOMElement();
});
