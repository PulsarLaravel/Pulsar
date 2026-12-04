import { render, screen } from '@testing-library/react';
import { expect, test } from 'vitest';

import Hello from './Hello';

test('greets the signed-in admin', () => {
    render(<Hello message="Admin panel is alive" user={{ name: 'Ada' }} />);

    expect(screen.getByText('Admin panel is alive')).toBeInTheDocument();
    expect(screen.getByText('Ada')).toBeInTheDocument();
});
