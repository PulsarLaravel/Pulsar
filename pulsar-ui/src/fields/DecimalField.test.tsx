import { render, screen } from '@testing-library/react';
import { expect, test } from 'vitest';

import type { FieldDescriptor } from '@/protocol';

import { DecimalField } from './DecimalField';

const field: FieldDescriptor = {
    attribute: 'rating',
    label: 'Rating',
    component: 'decimal',
    required: false,
    sortable: true,
    places: 2,
    min: '0',
    max: '5',
    visibility: { index: true, detail: true, form: true },
};

test('the index shows the decimal exactly as sent', () => {
    render(<DecimalField.Index field={field} value="4.90" />);

    expect(screen.getByText('4.90')).toBeInTheDocument();
});

test('the form is a decimal text input holding the string', () => {
    render(<DecimalField.Form field={field} value="4.92" name="rating" />);

    const input = screen.getByLabelText('Rating');
    expect(input).toHaveAttribute('inputmode', 'decimal');
    expect(input).toHaveAttribute('name', 'rating');
    expect(input).toHaveValue('4.92');
});
