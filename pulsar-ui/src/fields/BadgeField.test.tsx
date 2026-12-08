import { render, screen } from '@testing-library/react';
import { expect, test } from 'vitest';

import type { FieldDescriptor } from '@/protocol';

import { BadgeField } from './BadgeField';

const field: FieldDescriptor = {
    attribute: 'status',
    label: 'Status',
    component: 'badge',
    required: false,
    sortable: true,
    map: { out: 'info' },
    visibility: { index: true, detail: true, form: false },
};

test('a mapped value shows its variant', () => {
    render(<BadgeField.Index field={field} value="out" />);

    expect(screen.getByText('Out')).toHaveAttribute('data-variant', 'info');
});

test('an unmapped value is neutral', () => {
    render(<BadgeField.Detail field={field} value="maintenance" />);

    expect(screen.getByText('Maintenance')).toHaveAttribute('data-variant', 'neutral');
});

test('a badge has no form input', () => {
    expect(BadgeField).not.toHaveProperty('Form');
});
