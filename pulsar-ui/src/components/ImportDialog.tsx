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
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';

function problemsOf(errors: Record<string, string | string[]>) {
    const problems = errors.import;
    if (problems === undefined) {
        return [];
    }

    const messages = Array.isArray(problems)
        ? problems
        : [problems];

    return messages.flatMap((message) => message.split('\n')).filter((line) => line !== '');
}

type ImportDialogProps = {
    url: string;
    label: string;
};

export function ImportDialog({ url, label }: ImportDialogProps) {
    const errors = usePage<{ errors?: Record<string, string | string[]> }>().props.errors ?? {};
    const problems = problemsOf(errors);
    const [open, setOpen] = useState(problems.length > 0);

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        const input = event.currentTarget.elements.namedItem('file');
        const file = input instanceof HTMLInputElement
            ? input.files?.[0]
            : undefined;
        if (file === undefined) {
            return;
        }
        router.post(url, { file }, {
            forceFormData: true,
            preserveScroll: true,
            preserveState: true,
            onSuccess: () => setOpen(false),
        });
    }

    return (
        <AlertDialog open={open} onOpenChange={setOpen}>
            <AlertDialogTrigger asChild>
                <Button type="button" variant="outline">
                    Import
                </Button>
            </AlertDialogTrigger>
            <AlertDialogContent>
                <form onSubmit={submit} noValidate className="grid gap-5">
                    <AlertDialogHeader>
                        <AlertDialogTitle>Import {label}</AlertDialogTitle>
                        <AlertDialogDescription>
                            Upload a CSV or Excel file. Rows with an id update that record; rows without one create a record.
                        </AlertDialogDescription>
                    </AlertDialogHeader>
                    {problems.length > 0 && (
                        <ul role="alert" className="grid list-disc gap-1 pl-5 text-sm text-destructive">
                            {problems.map((problem) => (
                                <li key={problem}>{problem}</li>
                            ))}
                        </ul>
                    )}
                    <div className="grid gap-2">
                        <Label htmlFor="import-file">File</Label>
                        <Input id="import-file" name="file" type="file" accept=".csv,.xlsx" />
                    </div>
                    <AlertDialogFooter>
                        <AlertDialogCancel type="button">Cancel</AlertDialogCancel>
                        <Button type="submit">Import</Button>
                    </AlertDialogFooter>
                </form>
            </AlertDialogContent>
        </AlertDialog>
    );
}
