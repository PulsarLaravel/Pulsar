import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';

import type { FieldDescriptor } from '@/protocol';

import { DateField } from './DateField';

const field: FieldDescriptor = {
    attribute: 'license_expiry',
    label: 'License expiry',
    component: 'date',
    required: true,
    sortable: true,
    visibility: { index: true, detail: true, form: true },
};

test('the index and detail show the date in words', () => {
    render(<DateField.Index field={field} value="2028-04-30" />);
    expect(screen.getByText('April 30th, 2028')).toBeInTheDocument();
});

test('a blank date shows an empty marker', () => {
    render(<DateField.Detail field={field} value={null} />);
    expect(screen.getByText('—')).toBeInTheDocument();
});

test('the form submits the stored date as YYYY-MM-DD', () => {
    const { container } = render(<DateField.Form field={field} value="2028-04-30" name="license_expiry" />);

    expect(container.querySelector('input[name="license_expiry"]')).toHaveValue('2028-04-30');
    expect(screen.getByRole('button', { name: 'License expiry' })).toHaveTextContent('April 30th, 2028');
});

test('picking a day in the calendar changes the submitted date', async () => {
    const { container } = render(<DateField.Form field={field} value="2028-04-30" name="license_expiry" />);

    await userEvent.click(screen.getByRole('button', { name: 'License expiry' }));
    await userEvent.click(await screen.findByRole('button', { name: /April 15th, 2028/ }));

    expect(container.querySelector('input[name="license_expiry"]')).toHaveValue('2028-04-15');
    expect(screen.getByRole('button', { name: 'License expiry' })).toHaveTextContent('April 15th, 2028');
});

test('an empty form asks for a date', () => {
    const { container } = render(<DateField.Form field={field} value={null} name="license_expiry" />);

    expect(container.querySelector('input[name="license_expiry"]')).toHaveValue('');
    expect(screen.getByRole('button', { name: 'License expiry' })).toHaveTextContent('Pick a date');
});
