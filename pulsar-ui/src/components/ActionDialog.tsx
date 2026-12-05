import { router, usePage } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import {
    AlertDialog,
    AlertDialogCancel,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogFooter,
    AlertDialogHeader,
    AlertDialogTitle,
    AlertDialogTrigger,
} from '@/components/ui/alert-dialog';
import { Button } from '@/components/ui/button';
import { fieldComponents, typedValues } from '@/fields';
import type { ResourceAction } from '@/protocol';

export function actionUrl(panelPath: string, resourceKey: string, actionKey: string) {
    return `${panelPath}/resources/${resourceKey}/actions/${actionKey}`;
}

function runAction(url: string, data: Record<string, unknown>, onSuccess: () => void) {
    router.post(url, data as never, { preserveScroll: true, preserveState: true, onSuccess });
}

type ActionButtonProps = {
    action: ResourceAction;
    url: string;
    ids: number[];
    size?: 'default' | 'sm';
    onDone?: () => void;
};

export function ActionButton({ action, url, ids, size = 'default', onDone = () => undefined }: ActionButtonProps) {
    const [open, setOpen] = useState(false);
    const errors = usePage<{ errors?: Record<string, string> }>().props.errors ?? {};
    const variant = action.destructive
        ? 'destructive'
        : 'outline';

    if (action.fields.length === 0 && action.confirm === null) {
        return (
            <Button type="button" variant={variant} size={size} onClick={() => runAction(url, { ids }, onDone)}>
                {action.label}
            </Button>
        );
    }

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        const submitted = Object.fromEntries(new FormData(event.currentTarget));
        runAction(url, { ids, ...typedValues(action.fields, submitted) }, () => {
            setOpen(false);
            onDone();
        });
    }

    return (
        <AlertDialog open={open} onOpenChange={setOpen}>
            <AlertDialogTrigger asChild>
                <Button type="button" variant={variant} size={size}>
                    {action.label}
                </Button>
            </AlertDialogTrigger>
            <AlertDialogContent>
                <form onSubmit={submit} noValidate className="grid gap-5">
                    <AlertDialogHeader>
                        <AlertDialogTitle>{action.label}</AlertDialogTitle>
                        <AlertDialogDescription>{action.confirm ?? 'Fill in the fields below.'}</AlertDialogDescription>
                    </AlertDialogHeader>
                    {errors.ids && (
                        <p role="alert" className="text-sm text-destructive">
                            {errors.ids}
                        </p>
                    )}
                    {action.fields.map((field) => {
                        const Input = fieldComponents(field.component).Form;
                        if (!Input) {
                            return null;
                        }

                        return <Input key={field.attribute} field={field} name={field.attribute} value={undefined} error={errors[field.attribute]} />;
                    })}
                    <AlertDialogFooter>
                        <AlertDialogCancel type="button">Close</AlertDialogCancel>
                        <Button type="submit" variant={variant}>
                            {action.label}
                        </Button>
                    </AlertDialogFooter>
                </form>
            </AlertDialogContent>
        </AlertDialog>
    );
}
