import { render, screen } from '@testing-library/react';
import { expect, test } from 'vitest';

import type { FieldDescriptor } from '@/protocol';

import { BelongsToField } from './BelongsToField';
import { typedValues } from '.';

const field: FieldDescriptor = {
    attribute: 'location_id',
    label: 'Location',
    component: 'belongs_to',
    required: true,
    sortable: true,
    resource: 'locations',
    options: [
        { value: 3, label: 'Acme JFK Garage' },
        { value: 1, label: "Acme O'Hare Garage" },
    ],
    visibility: { index: true, detail: true, form: true },
};

test('a related record in scope links to it', () => {
    render(<BelongsToField.Index field={field} value={{ id: 1, title: "Acme O'Hare Garage", href: '/admin/resources/locations/1' }} />);

    expect(screen.getByRole('link', { name: "Acme O'Hare Garage" })).toHaveAttribute('href', '/admin/resources/locations/1');
});

test('a related record that cannot be viewed shows its title without a link', () => {
    render(<BelongsToField.Detail field={field} value={{ id: 1, title: "Acme O'Hare Garage", href: null }} />);

    expect(screen.getByText("Acme O'Hare Garage")).toBeInTheDocument();
    expect(screen.queryByRole('link')).not.toBeInTheDocument();
});

test('a related record outside scope shows only its id', () => {
    render(<BelongsToField.Index field={field} value={{ id: 1, title: null, href: null }} />);

    expect(screen.getByText('#1')).toBeInTheDocument();
    expect(screen.queryByRole('link')).not.toBeInTheDocument();
});

test('the form picks from the options with the current id selected', () => {
    render(<BelongsToField.Form field={field} value={1} name="location_id" />);

    const select = screen.getByLabelText('Location');
    expect(select).toHaveValue('1');
    expect(Array.from((select as HTMLSelectElement).options).map((option) => option.text)).toEqual([
        'Choose location…',
        'Acme JFK Garage',
        "Acme O'Hare Garage",
    ]);
});

test('a locked relation shows its label and submits it hidden', () => {
    const { container } = render(<BelongsToField.Form field={{ ...field, locked: true }} value={1} name="location_id" />);

    expect(screen.queryByRole('combobox')).not.toBeInTheDocument();
    expect(screen.getByText("Acme O'Hare Garage")).toBeInTheDocument();
    expect(container.querySelector('input[type="hidden"][name="location_id"]')).toHaveValue('1');
});

test('a submitted relation id is sent as a number', () => {
    expect(typedValues([field], { location_id: '3' })).toEqual({ location_id: 3 });
});
