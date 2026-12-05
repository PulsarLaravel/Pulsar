import { expect, test } from 'vitest';

import { fieldComponents, fields } from '.';

test('a component the UI does not know yet renders as text', () => {
    expect(fieldComponents('colour' as never)).toBe(fields.text);
});

test('a known component renders with its own field', () => {
    expect(fieldComponents('date')).toBe(fields.date);
});
