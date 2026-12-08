import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';

import type { FieldDescriptor } from '@/protocol';

import { ColorField } from './ColorField';

const field: FieldDescriptor = {
    attribute: 'color',
    label: 'Color',
    component: 'color',
    required: false,
    sortable: true,
    visibility: { index: false, detail: true, form: true },
};

test('detail shows the hex beside a swatch', () => {
    render(<ColorField.Detail field={field} value="#111111" />);

    expect(screen.getByText('#111111')).toBeInTheDocument();
    expect(screen.getByTestId('swatch')).toHaveStyle({ backgroundColor: 'rgb(17, 17, 17)' });
});

test('the form keeps the picker and the hex text in step', async () => {
    const { container } = render(<ColorField.Form field={field} value="#111111" name="color" />);
    const text = screen.getByLabelText('Color');

    await userEvent.clear(text);
    await userEvent.type(text, '#1e3a8a');

    expect(container.querySelector('input[type="color"]')).toHaveValue('#1e3a8a');
    expect(container.querySelectorAll('input[name="color"]')).toHaveLength(1);
    expect(text).toHaveValue('#1e3a8a');
});
