import { render, screen, within } from '@testing-library/react';
import { expect, test } from 'vitest';

import type { FieldDescriptor } from '@/protocol';

import { componentsFor, typedValues } from './index';

const instructions: FieldDescriptor = {
    attribute: 'pickup_instructions',
    label: 'Pickup instructions',
    component: 'text',
    required: true,
    sortable: true,
    max: 500,
    locales: ['en', 'fr'],
    visibility: { index: false, detail: true, form: true },
};

const rendered: FieldDescriptor = { ...instructions, component: 'markdown', rendered: true };

test('the list shows the current translation as text', () => {
    const { Index } = componentsFor(instructions);
    render(<Index field={instructions} value="Door 5E" />);

    expect(screen.getByText('Door 5E')).toBeInTheDocument();
});

test('the detail page shows each translation under its language', () => {
    const { Detail } = componentsFor(instructions);
    render(<Detail field={instructions} value={{ en: 'Door 5E', fr: 'Porte 5E' }} />);

    expect(within(screen.getByRole('group', { name: 'EN' })).getByText('Door 5E')).toBeInTheDocument();
    expect(within(screen.getByRole('group', { name: 'FR' })).getByText('Porte 5E')).toBeInTheDocument();
});

test('a missing translation is left out and no translations show the empty mark', () => {
    const { Detail } = componentsFor(instructions);
    const { rerender } = render(<Detail field={instructions} value={{ en: 'Door 5E', fr: '' }} />);
    expect(screen.queryByRole('group', { name: 'FR' })).not.toBeInTheDocument();

    rerender(<Detail field={instructions} value={{ en: '', fr: '' }} />);
    expect(screen.getByText('—')).toBeInTheDocument();
});

test('markdown translations render their html', () => {
    const { Detail } = componentsFor(rendered);
    render(<Detail field={rendered} value={{ en: '<p><strong>Door 5E</strong></p>', fr: '' }} />);

    expect(screen.getByText('Door 5E').tagName).toBe('STRONG');
});

test('the form has one input per language, named for nested submission', () => {
    const Form = componentsFor(instructions).Form!;
    const { container } = render(<Form field={instructions} name="pickup_instructions" value={{ en: 'Door 5E', fr: 'Porte 5E' }} error="The pickup instructions (fr) field must not be longer than 500 characters." />);

    expect(screen.getByLabelText(/Pickup instructions \(EN\)/)).toHaveValue('Door 5E');
    expect(screen.getByLabelText(/Pickup instructions \(FR\)/)).toHaveValue('Porte 5E');
    expect(container.querySelector('[name="pickup_instructions[en]"]')).not.toBeNull();
    expect(container.querySelector('[name="pickup_instructions[fr]"]')).not.toBeNull();
    expect(screen.getAllByText(/must not be longer than 500/)).toHaveLength(1);
});

test('submitted translations become a map of the field locales', () => {
    expect(typedValues([instructions], { pickup_instructions: { en: 'Door 5E', fr: 'Porte 5E', de: 'Tür' } })).toEqual({
        pickup_instructions: { en: 'Door 5E', fr: 'Porte 5E' },
    });
    expect(typedValues([instructions], {})).toEqual({ pickup_instructions: { en: '', fr: '' } });
});

test('a markdown list cell shows its source as text, never as html', () => {
    const { Index } = componentsFor(rendered);
    const { container } = render(<Index field={rendered} value={'<img src="x" onerror="alert(1)">'} />);

    expect(container.querySelector('img')).toBeNull();
    expect(screen.getByText('<img src="x" onerror="alert(1)">')).toBeInTheDocument();
});
