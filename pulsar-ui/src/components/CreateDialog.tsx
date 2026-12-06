import { usePage } from '@inertiajs/react';
import { type MouseEvent, useEffect, useState } from 'react';

import { ResourceFormBody } from '@/components/ResourceFormBody';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';
import type { ResourceFormProps } from '@/protocol';

function withReturn(url: string, back: string) {
    const separator = url.includes('?')
        ? '&'
        : '?';

    return `${url}${separator}return=${encodeURIComponent(back)}`;
}

function opensElsewhere(event: MouseEvent<HTMLAnchorElement>) {
    return event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || event.button !== 0;
}

type CreateDialogProps = {
    href: string;
    title: string;
    open: boolean;
    onOpenChange: (open: boolean) => void;
};

function CreateDialog({ href, title, open, onOpenChange }: CreateDialogProps) {
    const page = usePage();
    const [form, setForm] = useState<ResourceFormProps | null>(null);
    const [failed, setFailed] = useState(false);
    const back = page.url.split('?')[0];

    useEffect(() => {
        if (!open) {
            return;
        }
        const controller = new AbortController();
        setForm(null);
        setFailed(false);
        fetch(href, {
            credentials: 'same-origin',
            signal: controller.signal,
            headers: {
                'Accept': 'text/html, application/xhtml+xml',
                'X-Inertia': 'true',
                'X-Inertia-Version': page.version ?? '',
                'X-Requested-With': 'XMLHttpRequest',
            },
        })
            .then(async (response) => {
                if (!response.ok) {
                    throw new Error(`The form answered ${response.status}.`);
                }
                const loaded = (await response.json()) as { props: ResourceFormProps };
                setForm(loaded.props);
            })
            .catch(() => {
                if (!controller.signal.aborted) {
                    setFailed(true);
                }
            });

        return () => controller.abort();
    }, [open, href, page.version]);

    function body() {
        if (form) {
            return (
                <ResourceFormBody
                    fields={form.fields}
                    values={form.values}
                    action={{ ...form.action, url: withReturn(form.action.url, back) }}
                    submitLabel={`Create ${form.resource.singular_label}`}
                    onSuccess={() => onOpenChange(false)}
                    cancel={(
                        <Button type="button" variant="ghost" size="sm" onClick={() => onOpenChange(false)}>
                            Cancel
                        </Button>
                    )}
                />
            );
        }
        if (failed) {
            return <p role="alert" className="px-4 py-6 text-[13px] text-destructive">The form couldn't be loaded. Try again, or open it in a new tab.</p>;
        }

        return <div role="status" aria-label="Loading the form" className="h-48 animate-pulse bg-muted/20" />;
    }

    return (
        <Dialog open={open} onOpenChange={onOpenChange}>
            <DialogContent aria-describedby={undefined}>
                <DialogTitle>{title}</DialogTitle>
                <div className="min-h-0 overflow-y-auto">{body()}</div>
            </DialogContent>
        </Dialog>
    );
}

export function CreateButton({ href, singular }: { href: string; singular: string }) {
    const [open, setOpen] = useState(false);
    const title = `Create ${singular}`;

    function click(event: MouseEvent<HTMLAnchorElement>) {
        if (opensElsewhere(event)) {
            return;
        }
        event.preventDefault();
        setOpen(true);
    }

    return (
        <>
            <Button asChild variant="outline" size="sm">
                <a href={href} onClick={click}>{title}</a>
            </Button>
            <CreateDialog href={href} title={title} open={open} onOpenChange={setOpen} />
        </>
    );
}
