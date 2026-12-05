import { type ChangeEvent, useState } from 'react';

import type { FieldValue, MediaItem } from '@/protocol';

import { FieldInput, inputId } from './FieldInput';
import { type DisplayProps, Empty, type FormProps } from './types';
import { formatSize, type Staged, upload } from './upload';

type Entry = { kind: 'kept'; item: MediaItem } | { kind: 'staged'; staged: Staged };

function items(value: FieldValue | undefined): MediaItem[] {
    if (!Array.isArray(value)) {
        return [];
    }

    return value.filter((entry): entry is MediaItem => typeof entry === 'object' && entry !== null && 'url' in entry);
}

function Thumbnail({ item }: { item: MediaItem }) {
    if (!item.thumbnail_url) {
        return <a href={item.url} className="underline">{item.name}</a>;
    }

    return (
        <a href={item.url} className="block">
            <img src={item.thumbnail_url} alt={item.name} className="size-16 rounded-md object-cover" />
        </a>
    );
}

function Images({ value }: DisplayProps) {
    const shown = items(value);
    if (shown.length === 0) {
        return <Empty />;
    }

    return (
        <div className="flex flex-wrap gap-2">
            {shown.map((item) => <Thumbnail key={item.id} item={item} />)}
        </div>
    );
}

function Download({ value }: DisplayProps) {
    const [file] = items(value);
    if (!file) {
        return <Empty />;
    }

    return (
        <span className="inline-flex items-baseline gap-2">
            <a href={file.url} className="underline">{file.name}</a>
            <span className="text-muted-foreground text-sm">{formatSize(file.size)}</span>
        </span>
    );
}

function entryName(entry: Entry) {
    if (entry.kind === 'kept') {
        return entry.item.name;
    }

    return entry.staged.name;
}

function entryKey(entry: Entry) {
    if (entry.kind === 'kept') {
        return `id-${entry.item.id}`;
    }

    return `upload-${entry.staged.token}`;
}

function reference(entry: Entry) {
    if (entry.kind === 'kept') {
        return { id: entry.item.id };
    }

    return { upload: entry.staged.token };
}

function mediaForm(multiple: boolean) {
    return function Form({ field, value, error, name }: FormProps) {
        const [entries, setEntries] = useState<Entry[]>(() => items(value).map((item) => ({ kind: 'kept', item })));
        const [uploading, setUploading] = useState(false);
        const [failure, setFailure] = useState<string>();

        async function choose(event: ChangeEvent<HTMLInputElement>) {
            const chosen = [...(event.target.files ?? [])];
            event.target.value = '';
            setFailure(undefined);
            setUploading(true);
            let next = entries;
            for (const file of chosen) {
                try {
                    const staged = await upload(field.upload_url ?? '', file);
                    const entry: Entry = { kind: 'staged', staged };
                    next = multiple
                        ? [...next, entry]
                        : [entry];
                    setEntries(next);
                } catch (problem) {
                    setFailure((problem as Error).message);
                }
            }
            setUploading(false);
        }

        return (
            <FieldInput field={field} error={failure ?? error}>
                {entries.length > 0 && (
                    <ul className="grid gap-1">
                        {entries.map((entry) => (
                            <li key={entryKey(entry)} className="flex items-center gap-2 text-sm">
                                {entry.kind === 'kept' && entry.item.thumbnail_url && (
                                    <img src={entry.item.thumbnail_url} alt="" className="size-10 rounded object-cover" />
                                )}
                                <span>{entryName(entry)}</span>
                                <button
                                    type="button"
                                    aria-label={`Remove ${entryName(entry)}`}
                                    onClick={() => setEntries(entries.filter((candidate) => candidate !== entry))}
                                    className="text-muted-foreground hover:text-foreground"
                                >
                                    ×
                                </button>
                            </li>
                        ))}
                    </ul>
                )}
                <input
                    id={inputId(field)}
                    type="file"
                    accept={(field.accept ?? []).join(',')}
                    multiple={multiple}
                    disabled={uploading}
                    onChange={choose}
                    aria-invalid={Boolean(failure ?? error)}
                    aria-describedby={failure ?? error
                        ? `${inputId(field)}-error`
                        : undefined}
                    className="text-sm"
                />
                <input type="hidden" name={name} value={JSON.stringify(entries.map(reference))} />
            </FieldInput>
        );
    };
}

export const ImageField = { Index: Images, Detail: Images, Form: mediaForm(false) };

export const ImagesField = { Index: Images, Detail: Images, Form: mediaForm(true) };

export const FileField = { Index: Download, Detail: Download, Form: mediaForm(false) };
