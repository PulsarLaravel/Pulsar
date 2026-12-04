import type { FieldDescriptor, FieldValue } from '@/protocol';

export type DisplayProps = { field: FieldDescriptor; value: FieldValue | undefined };

export type FormProps = { field: FieldDescriptor; value: FieldValue | undefined; error?: string; name: string };

export function blank(value: FieldValue | undefined) {
    return value === null || value === undefined || value === '';
}

export function Empty() {
    return <span className="text-muted-foreground">—</span>;
}
