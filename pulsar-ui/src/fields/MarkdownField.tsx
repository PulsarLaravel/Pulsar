import { FieldInput, inputId } from './FieldInput';
import { blank, type DisplayProps, Empty, type FormProps } from './types';

function Index({ value }: DisplayProps) {
    if (blank(value)) {
        return <Empty />;
    }

    return <span className="line-clamp-2">{String(value)}</span>;
}

function Detail({ field, value }: DisplayProps) {
    if (blank(value)) {
        return <Empty />;
    }
    if (!field.rendered) {
        return <p className="whitespace-pre-wrap">{String(value)}</p>;
    }

    return <div className="panel-markdown" dangerouslySetInnerHTML={{ __html: String(value) }} />;
}

function Form({ field, value, error, name }: FormProps) {
    return (
        <FieldInput field={field} error={error}>
            <textarea
                id={inputId(field)}
                name={name}
                rows={8}
                defaultValue={blank(value)
                    ? ''
                    : String(value)}
                required={field.required}
                aria-invalid={Boolean(error)}
                aria-describedby={error
                    ? `${inputId(field)}-error`
                    : undefined}
                className="min-h-32 w-full rounded-md border border-input bg-transparent px-3 py-2 font-mono text-sm shadow-xs outline-none focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50 aria-invalid:border-destructive"
            />
        </FieldInput>
    );
}

export const MarkdownField = { Index, Detail, Form };
