import { Link } from '@inertiajs/react';

import type { MorphValue } from '@/protocol';

import { type DisplayProps, Empty } from './types';

function isMorph(value: DisplayProps['value']): value is MorphValue {
    return typeof value === 'object' && value !== null && 'type' in value && 'id' in value;
}

function Display({ field, value }: DisplayProps) {
    if (!isMorph(value)) {
        return <Empty />;
    }
    const typeLabel = field.types?.find((type) => type.value === value.type)?.label ?? value.type;
    if (value.title === null) {
        return (
            <span className="text-muted-foreground">
                {typeLabel} #{value.id}
            </span>
        );
    }

    return (
        <span>
            <span className="text-muted-foreground">{typeLabel}: </span>
            {value.href === null
                ? value.title
                : (
                    <Link href={value.href} className="underline-offset-4 hover:underline">
                        {value.title}
                    </Link>
                )}
        </span>
    );
}

export const MorphToField = { Index: Display, Detail: Display };
