import { type KeyboardEvent, useState } from 'react';

import { Badge } from '@/components/ui/badge';
import { Input } from '@/components/ui/input';
import type { FieldValue } from '@/protocol';

import { FieldInput, inputId } from './FieldInput';
import { type DisplayProps, Empty, type FormProps } from './types';

function names(value: FieldValue | undefined): string[] {
    if (!Array.isArray(value)) {
        return [];
    }

    return value.map(String);
}

function Display({ value }: DisplayProps) {
    const tags = names(value);
    if (tags.length === 0) {
        return <Empty />;
    }

    return (
        <div className="flex flex-wrap gap-1">
            {tags.map((tag) => (
                <Badge key={tag} variant="neutral">
                    {tag}
                </Badge>
            ))}
        </div>
    );
}

function Form({ field, value, error, name }: FormProps) {
    const [tags, setTags] = useState(() => names(value));
    const [draft, setDraft] = useState('');
    const suggestions = `${inputId(field)}-suggestions`;

    function add() {
        const tag = draft.trim();
        setDraft('');
        if (tag === '' || tags.includes(tag)) {
            return;
        }
        setTags([...tags, tag]);
    }

    function onKeyDown(event: KeyboardEvent<HTMLInputElement>) {
        if (event.key !== 'Enter' && event.key !== ',') {
            return;
        }
        event.preventDefault();
        add();
    }

    return (
        <FieldInput field={field} error={error}>
            {tags.length > 0 && (
                <div className="flex flex-wrap gap-1">
                    {tags.map((tag) => (
                        <Badge key={tag} variant="neutral" className="gap-1">
                            {tag}
                            <button
                                type="button"
                                aria-label={`Remove ${tag}`}
                                onClick={() => setTags(tags.filter((candidate) => candidate !== tag))}
                                className="text-muted-foreground hover:text-foreground"
                            >
                                ×
                            </button>
                            <input type="hidden" name={`${name}[]`} value={tag} />
                        </Badge>
                    ))}
                </div>
            )}
            <Input
                id={inputId(field)}
                list={suggestions}
                value={draft}
                onChange={(event) => setDraft(event.target.value)}
                onKeyDown={onKeyDown}
                onBlur={add}
                aria-invalid={Boolean(error)}
                aria-describedby={error
                    ? `${inputId(field)}-error`
                    : undefined}
            />
            <datalist id={suggestions}>
                {(field.options ?? []).map((option) => (
                    <option key={String(option.value)} value={String(option.value)} />
                ))}
            </datalist>
        </FieldInput>
    );
}

export const TagsField = { Index: Display, Detail: Display, Form };
