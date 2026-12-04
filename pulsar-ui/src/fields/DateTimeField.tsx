import { blank, type DisplayProps, Empty } from './types';

function Display({ value }: DisplayProps) {
    if (blank(value)) {
        return <Empty />;
    }

    const moment = new Date(String(value));

    return (
        <time dateTime={String(value)}>
            {new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' }).format(moment)}
        </time>
    );
}

export const DateTimeField = { Index: Display, Detail: Display, Form: () => null };
