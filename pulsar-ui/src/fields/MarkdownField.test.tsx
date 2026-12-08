import { render, screen } from '@testing-library/react';
import { expect, test } from 'vitest';

import type { FieldDescriptor } from '@/protocol';

import { MarkdownField } from './MarkdownField';

const field: FieldDescriptor = {
    attribute: 'notes',
    label: 'Notes',
    component: 'markdown',
    required: false,
    sortable: true,
    rendered: true,
    visibility: { index: false, detail: true, form: true },
};

test('detail shows the rendered html', () => {
    render(<MarkdownField.Detail field={field} value="<h2>Service</h2><p>Oil <strong>changed</strong></p>" />);

    expect(screen.getByRole('heading', { name: 'Service' })).toBeInTheDocument();
    expect(screen.getByText('changed').tagName).toBe('STRONG');
});

test('detail shows the source as text when the server did not render it', () => {
    const { container } = render(<MarkdownField.Detail field={{ ...field, rendered: false }} value={'## Service\n<b>x</b>'} />);

    expect(container.querySelector('h2')).toBeNull();
    expect(container.querySelector('b')).toBeNull();
    expect(screen.getByText(/## Service/)).toHaveClass('whitespace-pre-wrap');
});

test('the form edits the source in a textarea', () => {
    render(<MarkdownField.Form field={field} value="## Service" name="notes" />);

    const textarea = screen.getByLabelText('Notes');
    expect(textarea.tagName).toBe('TEXTAREA');
    expect(textarea).toHaveValue('## Service');
    expect(textarea).toHaveAttribute('name', 'notes');
});
