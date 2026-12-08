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
        sortable: true,
        options: [{ value: 1, label: 'One' }, { value: 2, label: 'Two' }],
        visibility: { index: false, detail: true, form: true },
    };

    expect(typedValues([checklist], { roles: ['2'] })).toEqual({ roles: [2] });
    expect(typedValues([checklist], {})).toEqual({ roles: [] });
});

test('tags submit their trimmed names, or none', () => {
    const tags = {
        attribute: 'features',
        label: 'Features',
        component: 'tags' as const,
        required: false,
        sortable: false,
        visibility: { index: false, detail: true, form: true },
    };

    expect(typedValues([tags], { features: [' Wi-Fi ', '', 'Cooler'] })).toEqual({ features: ['Wi-Fi', 'Cooler'] });
    expect(typedValues([tags], {})).toEqual({ features: [] });
});

test('media fields submit their kept ids and upload tokens, or none', () => {
    const photos = {
        attribute: 'photos',
        label: 'Photos',
        component: 'images' as const,
        required: false,
        sortable: false,
        visibility: { index: false, detail: true, form: true },
    };

    expect(typedValues([photos], { photos: '[{"id":1},{"upload":"t9"}]' })).toEqual({ photos: [{ id: 1 }, { upload: 't9' }] });
    expect(typedValues([photos], {})).toEqual({ photos: [] });
    expect(typedValues([photos], { photos: 'not json' })).toEqual({ photos: [] });
});
