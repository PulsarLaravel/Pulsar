import { render, screen } from '@testing-library/react';
import { expect, test } from 'vitest';

import type { FieldDescriptor } from '@/protocol';

import { MorphToField } from './MorphToField';

const field: FieldDescriptor = {
    attribute: 'unavailable',
    label: 'Applies to',
    component: 'morph_to',
    required: false,
    sortable: false,
    types: [
        { value: 'car', resource: 'cars', label: 'Car' },
        { value: 'driver', resource: 'drivers', label: 'Driver' },
    ],
    visibility: { index: true, detail: true, form: false },
};

test('a related record in scope shows its type and links to it', () => {
    const { container } = render(
        <MorphToField.Index field={field} value={{ type: 'driver', id: 2, title: 'Priya Shah', href: '/admin/resources/drivers/2' }} />,
    );

    expect(container).toHaveTextContent('Driver: Priya Shah');
    expect(screen.getByRole('link', { name: 'Priya Shah' })).toHaveAttribute('href', '/admin/resources/drivers/2');
});

test('a related record that cannot be viewed shows its title without a link', () => {
    const { container } = render(<MorphToField.Detail field={field} value={{ type: 'car', id: 4, title: '2025 BMW 7 Series · FLT-0004', href: null }} />);

    expect(container).toHaveTextContent('Car: 2025 BMW 7 Series · FLT-0004');
    expect(screen.queryByRole('link')).not.toBeInTheDocument();
});

test('a related record outside scope shows its type and id only', () => {
    const { container } = render(<MorphToField.Index field={field} value={{ type: 'driver', id: 2, title: null, href: null }} />);

    expect(container).toHaveTextContent('Driver #2');
    expect(screen.queryByRole('link')).not.toBeInTheDocument();
});
