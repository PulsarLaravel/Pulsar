import { render, screen } from '@testing-library/react';
import { expect, test } from 'vitest';

import type { FieldDescriptor } from '@/protocol';

import { fieldComponents } from './index';

const website: FieldDescriptor = {
    attribute: 'website',
    label: 'Website',
    component: 'url',
    required: false,
    sortable: true,
    link_text: null,
    visibility: { index: false, detail: true, form: true },
};

const calendar: FieldDescriptor = { ...website, attribute: 'google_calendar', label: 'Google Calendar', link_text: 'Add to Google Calendar' };

test('a url shows as a link that opens in a new tab', () => {
    const { Detail } = fieldComponents('url');
    render(<Detail field={website} value="https://acme.test" />);

    const link = screen.getByRole('link', { name: 'https://acme.test' });
    expect(link).toHaveAttribute('href', 'https://acme.test');
    expect(link).toHaveAttribute('target', '_blank');
    expect(link).toHaveAttribute('rel', 'noopener noreferrer');
});

test('link text replaces the address', () => {
    const { Index } = fieldComponents('url');
    render(<Index field={calendar} value="https://calendar.google.com/calendar/render?action=TEMPLATE" />);

    expect(screen.getByRole('link', { name: 'Add to Google Calendar' })).toHaveAttribute('href', 'https://calendar.google.com/calendar/render?action=TEMPLATE');
});

test('an empty value or an address that is not http shows no link', () => {
    const { Detail } = fieldComponents('url');
    const { container, rerender } = render(<Detail field={website} value={null} />);
    expect(container).toHaveTextContent('—');

    rerender(<Detail field={website} value="javascript:alert(1)" />);
    expect(screen.queryByRole('link')).not.toBeInTheDocument();
    expect(container).toHaveTextContent('javascript:alert(1)');
});

test('the form uses a url input', () => {
    const { Form } = fieldComponents('url');
    if (!Form) {
        throw new Error('the url field has no form');
    }
    render(<Form field={website} value="https://acme.test" name="website" />);

    const input = screen.getByLabelText('Website');
    expect(input).toHaveAttribute('type', 'url');
    expect(input).toHaveValue('https://acme.test');
});
