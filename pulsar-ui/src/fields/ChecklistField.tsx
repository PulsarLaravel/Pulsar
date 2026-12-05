import { useState } from 'react';

import { Button } from '@/components/ui/button';
import type { FieldValue, FieldOption } from '@/protocol';

import { inputId } from './FieldInput';
import { type DisplayProps, Empty, type FormProps } from './types';

type Group = { name: string; options: FieldOption[] };

function grouped(options: FieldOption[] = []): Group[] {
    const groups: Group[] = [];
    for (const option of options) {
        const name = option.group ?? '';
        const existing = groups.find((group) => group.name === name);
        if (existing) {
            existing.options.push(option);
            continue;
        }
        groups.push({ name, options: [option] });
    }

    return groups;
}

function chosen(value: FieldValue | undefined): string[] {
    if (!Array.isArray(value)) {
        return [];
    }

    return value.map(String);
}

function Display({ field, value }: DisplayProps) {
    const ticked = chosen(value);
    const groups = grouped(field.options)
        .map((group) => ({ ...group, options: group.options.filter((option) => ticked.includes(String(option.value))) }))
        .filter((group) => group.options.length > 0);
    if (groups.length === 0) {
        return <Empty />;
    }

    return (
        <div className="grid gap-2">
            {groups.map((group) => (
                <div key={group.name} role="group" aria-label={group.name || field.label} className="grid gap-1">
                    {group.name && <span className="text-xs font-medium text-muted-foreground">{group.name}</span>}
                    <span>{group.options.map((option) => option.label).join(', ')}</span>
                </div>
            ))}
        </div>
    );
}

function Form({ field, value, error, name }: FormProps) {
    const [ticked, setTicked] = useState(() => chosen(value));

    function toggle(option: string, checked: boolean) {
        setTicked((current) => {
            if (checked) {
                return [...current, option];
            }

            return current.filter((candidate) => candidate !== option);
        });
    }

    function selectAll(group: Group) {
        setTicked((current) => [
            ...current,
            ...group.options.map((option) => String(option.value)).filter((option) => !current.includes(option)),
        ]);
    }

    return (
        <fieldset className="grid gap-3" aria-invalid={Boolean(error)} aria-describedby={error
            ? `${inputId(field)}-error`
            : undefined}>
            <legend className="mb-2 text-sm font-medium">{field.label}</legend>
            {grouped(field.options).map((group) => (
                <fieldset key={group.name} aria-label={group.name || field.label} className="grid gap-2 rounded-md border p-3">
                    <div className="flex items-center justify-between gap-2">
                        <span className="text-sm font-medium">{group.name}</span>
                        <Button type="button" variant="ghost" size="sm" onClick={() => selectAll(group)}>
                            Select all
                        </Button>
                    </div>
                    <div className="grid gap-1 sm:grid-cols-2">
                        {group.options.map((option) => {
                            const optionValue = String(option.value);

                            return (
                                <label key={optionValue} className="flex items-center gap-2 text-sm">
                                    <input
                                        type="checkbox"
                                        name={`${name}[]`}
                                        value={optionValue}
                                        checked={ticked.includes(optionValue)}
                                        onChange={(event) => toggle(optionValue, event.target.checked)}
                                        className="size-4 accent-primary"
                                    />
                                    {option.label}
                                </label>
                            );
                        })}
                    </div>
                </fieldset>
            ))}
            {error && (
                <p id={`${inputId(field)}-error`} className="text-sm text-destructive">
                    {error}
                </p>
            )}
        </fieldset>
    );
}

export const ChecklistField = { Index: Display, Detail: Display, Form };
