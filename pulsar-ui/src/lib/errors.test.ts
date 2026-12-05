import { expect, test } from 'vitest';

import { firstError } from '@/lib/errors';

test('a field shows the first of its messages', () => {
    expect(firstError(['The vin field is required.', 'Another.'])).toBe('The vin field is required.');
    expect(firstError('The vin field is required.')).toBe('The vin field is required.');
    expect(firstError(undefined)).toBeUndefined();
});
