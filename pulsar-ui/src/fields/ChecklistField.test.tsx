import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';

import type { FieldDescriptor } from '@/protocol';

import { ChecklistField } from './ChecklistField';

const field: FieldDescriptor = {
    attribute: 'permissions',
    label: 'Permissions',
    component: 'checklist',
    required: false,
    sortable: true,
    options: [
        { value: 'view cars', label: 'View', group: 'Cars' },
        { value: 'update cars', label: 'Update', group: 'Cars' },
        { value: 'view drivers', label: 'View', group: 'Drivers' },
        { value: 'export cars', label: 'export cars', group: 'Other' },
    ],
    visibility: { index: false, detail: true, form: true },
};

function renderForm(value: string[]) {
    render(
        <form aria-label="role">
            <ChecklistField.Form field={field} name="permissions" value={value} />
        </form>,
    );
}

test('grouped checkboxes are ticked from the value', () => {
    renderForm(['view cars', 'view drivers']);

    const cars = screen.getByRole('group', { name: 'Cars' });
    expect(within(cars).getByRole('checkbox', { name: 'View' })).toBeChecked();
    expect(within(cars).getByRole('checkbox', { name: 'Update' })).not.toBeChecked();
    expect(within(screen.getByRole('group', { name: 'Drivers' })).getByRole('checkbox', { name: 'View' })).toBeChecked();
    expect(within(cars).getByRole('checkbox', { name: 'View' })).toHaveAttribute('name', 'permissions[]');
});

test('select all ticks every box in its group only', async () => {
    renderForm([]);

    await userEvent.click(within(screen.getByRole('group', { name: 'Cars' })).getByRole('button', { name: 'Select all' }));

    const form = screen.getByRole('form', { name: 'role' }) as HTMLFormElement;
    expect(new FormData(form).getAll('permissions[]')).toEqual(['view cars', 'update cars']);
});

test('the detail lists labels by group', () => {
    render(<ChecklistField.Detail field={field} value={['update cars', 'export cars']} />);

    const cars = screen.getByRole('group', { name: 'Cars' });
    expect(within(cars).getByText('Update')).toBeInTheDocument();
    expect(within(screen.getByRole('group', { name: 'Other' })).getByText('export cars')).toBeInTheDocument();
    expect(screen.queryByRole('group', { name: 'Drivers' })).not.toBeInTheDocument();
});

test('an empty checklist detail shows a dash', () => {
    render(<ChecklistField.Detail field={field} value={[]} />);

    expect(screen.getByText('—')).toBeInTheDocument();
});
