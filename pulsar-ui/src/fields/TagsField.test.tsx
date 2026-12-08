import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';

import type { FieldDescriptor } from '@/protocol';

import { TagsField } from './TagsField';

const field: FieldDescriptor = {
    attribute: 'features',
    label: 'Features',
    component: 'tags',
    required: false,
    sortable: false,
    options: [
        { value: 'Wi-Fi', label: 'Wi-Fi' },
        { value: 'Privacy glass', label: 'Privacy glass' },
    ],
    visibility: { index: false, detail: true, form: true },
};

function submitted(container: HTMLElement) {
    return [...container.querySelectorAll<HTMLInputElement>('input[name="features[]"]')].map((input) => input.value);
}

test('detail shows each tag', () => {
    render(<TagsField.Detail field={field} value={['Wi-Fi', 'Massage seats']} />);

    expect(screen.getByText('Wi-Fi')).toBeInTheDocument();
    expect(screen.getByText('Massage seats')).toBeInTheDocument();
});

test('detail with no tags shows the empty mark', () => {
    render(<TagsField.Detail field={field} value={[]} />);

    expect(screen.getByText('—')).toBeInTheDocument();
});

test('the form adds tags on enter and comma and removes them', async () => {
    const { container } = render(<TagsField.Form field={field} value={['Wi-Fi']} name="features" />);
    const input = screen.getByLabelText('Features');

    await userEvent.type(input, 'Massage seats{Enter}Cooler,');
    expect(submitted(container)).toEqual(['Wi-Fi', 'Massage seats', 'Cooler']);
    expect(input).toHaveValue('');

    await userEvent.click(screen.getByRole('button', { name: 'Remove Wi-Fi' }));
    expect(submitted(container)).toEqual(['Massage seats', 'Cooler']);
});

test('the form ignores blanks and repeats', async () => {
    const { container } = render(<TagsField.Form field={field} value={['Wi-Fi']} name="features" />);
    const input = screen.getByLabelText('Features');

    await userEvent.type(input, '   {Enter}Wi-Fi{Enter}');

    expect(submitted(container)).toEqual(['Wi-Fi']);
});

test('the form suggests the known tags', () => {
    const { container } = render(<TagsField.Form field={field} value={[]} name="features" />);

    const suggestions = [...container.querySelectorAll('datalist option')].map((option) => option.getAttribute('value'));
    expect(suggestions).toEqual(['Wi-Fi', 'Privacy glass']);
});
