import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import ResourceIndex from '@/pages/Panel/ResourceIndex';
import type { ResourceIndexProps } from '@/protocol';
import { example, renderPage } from '@/test/renderPage';

afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
});

function props(aiUrl: string | null = '/admin/ai'): ResourceIndexProps {
    const index = example<ResourceIndexProps>('Panel/ResourceIndex');

    return { ...index, panel: { ...index.panel, ai_url: aiUrl } };
}

function stream(events: [string, unknown][]): Response {
    const text = events.map(([name, data]) => `event: ${name}\ndata: ${JSON.stringify(data)}\n\n`).join('');
    const bytes = new TextEncoder().encode(text);
    const body = new ReadableStream({
        start(controller) {
            controller.enqueue(bytes.slice(0, 20));
            controller.enqueue(bytes.slice(20));
            controller.close();
        },
    });

    return new Response(body, { status: 200, headers: { 'Content-Type': 'text/event-stream' } });
}

function json(data: unknown, status = 200): Response {
    return new Response(JSON.stringify(data), { status, headers: { 'Content-Type': 'application/json' } });
}

const carsRecords = {
    type: 'records',
    resource: 'cars',
    records: [
        { id: 4, title: '2024 Tesla Model 3 · FLT-0004', values: {} },
        { id: 2, title: '2023 Volvo XC40 · FLT-0002', values: {} },
    ],
    page: 1,
    per_page: 25,
    total: 2,
    last_page: 1,
};

test('without a provider there is no assistant button', () => {
    renderPage('Panel/ResourceIndex', ResourceIndex, props(null));

    expect(screen.queryByRole('button', { name: 'Assistant' })).not.toBeInTheDocument();
});

test('opening the assistant shows the latest conversation for the resource', async () => {
    const fetcher = vi.fn().mockResolvedValue(json({
        conversation: {
            id: 7,
            title: 'Free cars',
            pending: false,
            transcript: [
                { type: 'user', text: 'Which cars are free?' },
                { type: 'tool', id: 'toolu_1', name: 'cars_search', title: 'Search cars', blocks: [carsRecords], failed: false },
                { type: 'text', text: 'Two cars are free.' },
            ],
        },
    }));
    vi.stubGlobal('fetch', fetcher);
    renderPage('Panel/ResourceIndex', ResourceIndex, props());

    await userEvent.click(screen.getByRole('button', { name: 'Assistant' }));

    const panel = await screen.findByRole('complementary', { name: 'Assistant' });
    expect(fetcher).toHaveBeenCalledWith('/admin/ai/conversation?resource=cars', expect.objectContaining({ headers: expect.anything() }));
    expect(await within(panel).findByText('Which cars are free?')).toBeInTheDocument();
    expect(within(panel).getByText('Two cars are free.')).toBeInTheDocument();
    expect(within(panel).getByText('2024 Tesla Model 3 · FLT-0004')).toBeInTheDocument();
});

test('sending streams the reply and the tool cards', async () => {
    document.cookie = 'XSRF-TOKEN=abc%3D';
    const fetcher = vi.fn()
        .mockResolvedValueOnce(json({ conversation: null }))
        .mockResolvedValueOnce(stream([
            ['conversation', { id: 9 }],
            ['tool', { type: 'tool', id: 'toolu_1', name: 'cars_search', title: 'Search cars', blocks: [carsRecords], failed: false }],
            ['text', { text: 'Hello ' }],
            ['text', { text: 'there' }],
            ['done', {}],
        ]));
    vi.stubGlobal('fetch', fetcher);
    renderPage('Panel/ResourceIndex', ResourceIndex, { ...props(), search: 'o' });

    await userEvent.click(screen.getByRole('button', { name: 'Assistant' }));
    const panel = await screen.findByRole('complementary', { name: 'Assistant' });
    await userEvent.type(within(panel).getByLabelText('Message'), 'Which cars are free?');
    await userEvent.click(within(panel).getByRole('button', { name: 'Send' }));

    expect(await within(panel).findByText('Hello there')).toBeInTheDocument();
    expect(within(panel).getByText('Which cars are free?')).toBeInTheDocument();
    expect(within(panel).getByText('2023 Volvo XC40 · FLT-0002')).toBeInTheDocument();
    const [url, init] = fetcher.mock.calls[1];
    expect(url).toBe('/admin/ai/messages');
    expect(init.method).toBe('POST');
    expect(init.headers['X-XSRF-TOKEN']).toBe('abc=');
    expect(JSON.parse(init.body)).toEqual({
        conversation: null,
        text: 'Which cars are free?',
        context: { resource: 'cars', record: null, search: 'o', filters: {} },
    });
});

test('a confirmation waits for the admin and then continues', async () => {
    const fetcher = vi.fn()
        .mockResolvedValueOnce(json({ conversation: null }))
        .mockResolvedValueOnce(stream([
            ['conversation', { id: 9 }],
            ['confirmation', { type: 'confirmation', state: 'pending', tools: [{ id: 'toolu_2', name: 'cars_update', title: 'Update a car', arguments: { id: 4, mileage: 9100 } }] }],
            ['done', {}],
        ]))
        .mockResolvedValueOnce(stream([
            ['tool', { type: 'tool', id: 'toolu_2', name: 'cars_update', title: 'Update a car', blocks: [{ type: 'text', text: 'Saved car #4.' }], failed: false }],
            ['text', { text: 'Done.' }],
            ['done', {}],
        ]));
    vi.stubGlobal('fetch', fetcher);
    renderPage('Panel/ResourceIndex', ResourceIndex, props());

    await userEvent.click(screen.getByRole('button', { name: 'Assistant' }));
    const panel = await screen.findByRole('complementary', { name: 'Assistant' });
    await userEvent.type(within(panel).getByLabelText('Message'), 'Set car 4 to 9100 miles');
    await userEvent.click(within(panel).getByRole('button', { name: 'Send' }));
    const card = await within(panel).findByRole('group', { name: 'Confirm action' });
    expect(within(card).getByText('Update a car')).toBeInTheDocument();
    expect(within(panel).getByLabelText('Message')).toBeDisabled();

    await userEvent.click(within(card).getByRole('button', { name: 'Confirm' }));

    expect(await within(panel).findByText('Saved car #4.')).toBeInTheDocument();
    expect(within(panel).getByText('Done.')).toBeInTheDocument();
    expect(fetcher.mock.calls[2][0]).toBe('/admin/ai/conversations/9/confirm');
    expect(JSON.parse(fetcher.mock.calls[2][1].body)).toEqual({ decision: 'confirm' });
    await waitFor(() => expect(within(panel).getByLabelText('Message')).toBeEnabled());
});

test('a refused message shows the server message', async () => {
    const fetcher = vi.fn()
        .mockResolvedValueOnce(json({ conversation: null }))
        .mockResolvedValueOnce(json({ message: 'The given data was invalid.', errors: { text: ['The text field is required.'] } }, 422));
    vi.stubGlobal('fetch', fetcher);
    renderPage('Panel/ResourceIndex', ResourceIndex, props());

    await userEvent.click(screen.getByRole('button', { name: 'Assistant' }));
    const panel = await screen.findByRole('complementary', { name: 'Assistant' });
    await userEvent.type(within(panel).getByLabelText('Message'), ' ');
    await userEvent.click(within(panel).getByRole('button', { name: 'Send' }));

    expect(await within(panel).findByRole('alert')).toHaveTextContent('The text field is required.');
});

test('a new conversation clears the transcript', async () => {
    const fetcher = vi.fn().mockResolvedValue(json({
        conversation: { id: 7, title: 'Old', pending: false, transcript: [{ type: 'user', text: 'Earlier question' }] },
    }));
    vi.stubGlobal('fetch', fetcher);
    renderPage('Panel/ResourceIndex', ResourceIndex, props());

    await userEvent.click(screen.getByRole('button', { name: 'Assistant' }));
    const panel = await screen.findByRole('complementary', { name: 'Assistant' });
    await within(panel).findByText('Earlier question');
    await userEvent.click(within(panel).getByRole('button', { name: 'New conversation' }));

    expect(within(panel).queryByText('Earlier question')).not.toBeInTheDocument();
});
