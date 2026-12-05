import { expect, test } from 'vitest';

import { fieldComponents, fields, typedValues } from '.';

test('a component the UI does not know yet renders as text', () => {
    expect(fieldComponents('colour' as never)).toBe(fields.text);
});

test('a known component renders with its own field', () => {
    expect(fieldComponents('date')).toBe(fields.date);
});

test('a checklist submits the ticked option values, or none', () => {
    const checklist = {
        attribute: 'roles',
        label: 'Roles',
        component: 'checklist' as const,
        required: false,
        options: [{ value: 1, label: 'One' }, { value: 2, label: 'Two' }],
        visibility: { index: false, detail: true, form: true },
    };

    expect(typedValues([checklist], { roles: ['2'] })).toEqual({ roles: [2] });
    expect(typedValues([checklist], {})).toEqual({ roles: [] });
});
