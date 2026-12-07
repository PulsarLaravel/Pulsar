import { type FormEvent, useEffect, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';

type ToolBlock = { type: string; [key: string]: unknown };

type TranscriptBlock =
    | { type: 'user'; text: string }
    | { type: 'text'; text: string }
    | { type: 'notice'; text: string }
    | { type: 'tool'; id: string; name: string; title: string; blocks: ToolBlock[]; failed: boolean }
    | { type: 'confirmation'; tools: { id: string; name: string; title: string; arguments: Record<string, unknown> }[]; state: string };

type Conversation = { id: number; title: string; pending: boolean; transcript: TranscriptBlock[] };

export type AssistantContext = {
    resource: string;
    record: number | null;
    search: string;
    filters: Record<string, string>;
};

type AssistantPanelProps = {
    url: string;
    panelPath: string;
    context: AssistantContext;
    onClose: () => void;
};

function xsrfToken() {
    const match = document.cookie.match(/(?:^|; )XSRF-TOKEN=([^;]*)/);

    return match
        ? decodeURIComponent(match[1])
        : '';
}

function shown(value: unknown): string {
    if (value === null || value === undefined) {
        return '—';
    }
    if (Array.isArray(value)) {
        return value.map(shown).join(', ');
    }
    if (typeof value === 'object') {
        const titled = value as { title?: unknown; label?: unknown };

        return String(titled.title ?? titled.label ?? JSON.stringify(value));
    }

    return String(value);
}

async function firstProblem(response: Response) {
    const answer = await response.json().catch(() => ({}));
    const errors = (answer.errors ?? {}) as Record<string, string[] | string>;
    const first = Object.values(errors)[0];
    if (Array.isArray(first)) {
        return first[0];
    }

    return first ?? answer.message ?? 'The assistant is unavailable right now.';
}

function ToolResult({ block, panelPath }: { block: ToolBlock; panelPath: string }) {
    if (block.type === 'records') {
        const records = (block.records ?? []) as { id: number; title: string }[];

        return (
            <ul className="grid gap-1">
                {records.map((record) => (
                    <li key={record.id}>
                        <a href={`${panelPath}/resources/${String(block.resource)}/${record.id}`} className="underline-offset-4 hover:underline">
                            {record.title}
                        </a>
                    </li>
                ))}
                <li className="text-muted-foreground">{String(block.total)} in all</li>
            </ul>
        );
    }
    if (block.type === 'record') {
        const values = (block.values ?? {}) as Record<string, unknown>;

        return (
            <div>
                <a href={`${panelPath}/resources/${String(block.resource)}/${String(block.id)}`} className="font-medium underline-offset-4 hover:underline">
                    {String(block.title)}
                </a>
                <dl className="mt-1 grid grid-cols-[auto_1fr] gap-x-3 text-xs">
                    {Object.entries(values).map(([name, value]) => (
                        <div key={name} className="contents">
                            <dt className="text-muted-foreground">{name}</dt>
                            <dd>{shown(value)}</dd>
                        </div>
                    ))}
                </dl>
            </div>
        );
    }
    if (block.type === 'error') {
        const errors = (block.errors ?? {}) as Record<string, string[]>;

        return (
            <div className="text-destructive">
                <p>{String(block.message)}</p>
                <ul className="list-disc pl-4">
                    {Object.values(errors).flat().map((message) => <li key={message}>{message}</li>)}
                </ul>
            </div>
        );
    }

    return <p>{String(block.text ?? '')}</p>;
}

export function AssistantPanel({ url, panelPath, context, onClose }: AssistantPanelProps) {
    const [conversation, setConversation] = useState<number | null>(null);
    const [transcript, setTranscript] = useState<TranscriptBlock[]>([]);
    const [pending, setPending] = useState(false);
    const [busy, setBusy] = useState(false);
    const [problem, setProblem] = useState('');
    const [text, setText] = useState('');
    const bottom = useRef<HTMLDivElement>(null);

    useEffect(() => {
        let current = true;
        fetch(`${url}/conversation?resource=${encodeURIComponent(context.resource)}`, { headers: { Accept: 'application/json' } })
            .then((response) => response.json())
            .then((answer: { conversation: Conversation | null }) => {
                if (!current || !answer.conversation) {
                    return;
                }
                setConversation(answer.conversation.id);
                setTranscript(answer.conversation.transcript);
                setPending(answer.conversation.pending);
            })
            .catch(() => setProblem('The assistant is unavailable right now.'));

        return () => {
            current = false;
        };
    }, [url, context.resource]);

    useEffect(() => {
        bottom.current?.scrollIntoView?.({ block: 'end' });
    }, [transcript]);

    function apply(name: string, data: Record<string, unknown>) {
        if (name === 'conversation') {
            setConversation(Number(data.id));
            return;
        }
        if (name === 'text') {
            setTranscript((blocks) => {
                const last = blocks[blocks.length - 1];
                if (last?.type === 'text') {
                    return [...blocks.slice(0, -1), { type: 'text', text: last.text + String(data.text) }];
                }

                return [...blocks, { type: 'text', text: String(data.text) }];
            });
            return;
        }
        if (name === 'confirmation') {
            setPending(true);
        }
        if (name === 'tool' || name === 'confirmation' || name === 'notice') {
            setTranscript((blocks) => [...blocks, data as TranscriptBlock]);
        }
    }

    async function follow(response: Response) {
        if (!response.ok || !response.body) {
            setProblem(await firstProblem(response));
            return;
        }
        const reader = response.body.getReader();
        const decoder = new TextDecoder();
        let buffer = '';
        for (;;) {
            const { value, done } = await reader.read();
            if (done) {
                break;
            }
            buffer += decoder.decode(value, { stream: true });
            const events = buffer.split('\n\n');
            buffer = events.pop() ?? '';
            for (const event of events) {
                const name = event.match(/^event: (.*)$/m)?.[1] ?? 'message';
                const data = event.match(/^data: (.*)$/m)?.[1];
                if (data) {
                    apply(name, JSON.parse(data));
                }
            }
        }
    }

    async function post(path: string, body: unknown) {
        setBusy(true);
        setProblem('');
        try {
            const response = await fetch(path, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json', Accept: 'text/event-stream', 'X-XSRF-TOKEN': xsrfToken() },
                body: JSON.stringify(body),
            });
            await follow(response);
        } catch {
            setProblem('The assistant is unavailable right now.');
        } finally {
            setBusy(false);
        }
    }

    async function send(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        const message = text;
        setText('');
        if (message.trim() !== '') {
            setTranscript((blocks) => [...blocks, { type: 'user', text: message }]);
        }
        await post(`${url}/messages`, { conversation, text: message, context });
    }

    async function decide(decision: 'confirm' | 'cancel') {
        setPending(false);
        setTranscript((blocks) => blocks.map((block) => block.type === 'confirmation' && block.state === 'pending'
            ? { ...block, state: decision === 'confirm'
                ? 'confirmed'
                : 'cancelled' }
            : block));
        await post(`${url}/conversations/${conversation}/confirm`, { decision });
    }

    function restart() {
        setConversation(null);
        setTranscript([]);
        setPending(false);
        setProblem('');
    }

    return (
        <aside aria-label="Assistant" className="flex w-96 shrink-0 flex-col border-l bg-background">
            <div className="flex items-center justify-between border-b p-4">
                <h2 className="font-semibold">Assistant</h2>
                <div className="flex gap-2">
                    <Button type="button" variant="outline" size="sm" onClick={restart}>
                        New conversation
                    </Button>
                    <Button type="button" variant="ghost" size="sm" onClick={onClose}>
                        Close
                    </Button>
                </div>
            </div>
            <div className="flex-1 space-y-3 overflow-y-auto p-4 text-sm">
                {transcript.map((block, index) => {
                    if (block.type === 'user') {
                        return <p key={index} className="ml-8 rounded-md bg-muted p-2 whitespace-pre-wrap">{block.text}</p>;
                    }
                    if (block.type === 'text') {
                        return <p key={index} className="whitespace-pre-wrap">{block.text}</p>;
                    }
                    if (block.type === 'notice') {
                        return <p key={index} className="text-muted-foreground italic">{block.text}</p>;
                    }
                    if (block.type === 'tool') {
                        return (
                            <div key={index} className="rounded-md border p-2">
                                <p className="mb-1 text-xs font-medium text-muted-foreground">{block.title}</p>
                                {block.blocks.map((inner, position) => <ToolResult key={position} block={inner} panelPath={panelPath} />)}
                            </div>
                        );
                    }

                    return (
                        <fieldset key={index} aria-label="Confirm action" className="rounded-md border border-amber-300 p-2 dark:border-amber-800">
                            <ul className="mb-2 grid gap-1">
                                {block.tools.map((tool) => (
                                    <li key={tool.id}>
                                        <span className="font-medium">{tool.title}</span>
                                        <code className="block text-xs break-all text-muted-foreground">{JSON.stringify(tool.arguments)}</code>
                                    </li>
                                ))}
                            </ul>
                            {block.state === 'pending'
                                ? (
                                    <div className="flex gap-2">
                                        <Button type="button" size="sm" disabled={busy} onClick={() => decide('confirm')}>Confirm</Button>
                                        <Button type="button" size="sm" variant="outline" disabled={busy} onClick={() => decide('cancel')}>Cancel</Button>
                                    </div>
                                )
                                : <p className="text-xs text-muted-foreground">{block.state === 'confirmed'
                                    ? 'Confirmed'
                                    : 'Cancelled'}</p>}
                        </fieldset>
                    );
                })}
                <div ref={bottom} />
            </div>
            <form onSubmit={send} className="grid gap-2 border-t p-4">
                {problem && <p role="alert" className="text-sm text-destructive">{problem}</p>}
                <Label htmlFor="assistant-message">Message</Label>
                <Input id="assistant-message" value={text} disabled={busy || pending} onChange={(event) => setText(event.target.value)} />
                <Button type="submit" disabled={busy || pending}>
                    Send
                </Button>
            </form>
        </aside>
    );
}
