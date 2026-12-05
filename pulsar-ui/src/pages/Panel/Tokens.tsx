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
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { firstError } from '@/lib/errors';
import PanelLayout from '@/layouts/PanelLayout';
import type { ApiToken, TokensProps } from '@/protocol';

function when(timestamp: string | null) {
    if (timestamp === null) {
        return 'Never';
    }

    return new Date(timestamp).toLocaleString();
}

function RevokeButton({ token, url }: { token: ApiToken; url: string }) {
    return (
        <AlertDialog>
            <AlertDialogTrigger asChild>
                <Button type="button" variant="outline" size="sm">
                    Revoke
                </Button>
            </AlertDialogTrigger>
            <AlertDialogContent>
                <AlertDialogHeader>
                    <AlertDialogTitle>Revoke {token.name}?</AlertDialogTitle>
                    <AlertDialogDescription>Agents using this token lose access straight away.</AlertDialogDescription>
                </AlertDialogHeader>
                <AlertDialogFooter>
                    <AlertDialogCancel>Cancel</AlertDialogCancel>
                    <Button type="button" variant="destructive" onClick={() => router.delete(`${url}/${token.id}`, { preserveScroll: true })}>
                        Revoke
                    </Button>
                </AlertDialogFooter>
            </AlertDialogContent>
        </AlertDialog>
    );
}

export default function Tokens({ panel, tokens, mcp_url, errors }: TokensProps) {
    const flashed = usePage().flash?.token;
    const [name, setName] = useState('');
    const url = panel.tokens_url ?? `${panel.path}/tokens`;
    const nameError = firstError(errors?.name);

    function create(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        router.post(url, { name }, { preserveScroll: true, onSuccess: () => setName('') });
    }

    return (
        <PanelLayout title="API tokens">
            <p className="mb-4 text-sm text-muted-foreground">
                Give an agent such as Claude Code a token and this MCP address: <code className="font-mono">{mcp_url}</code>
            </p>
            {typeof flashed === 'string' && (
                <div role="status" className="mb-6 rounded-md border p-4">
                    <p className="mb-2 text-sm font-medium">Copy your new token now. It won't be shown again.</p>
                    <div className="flex items-center gap-2">
                        <code className="font-mono text-sm break-all">{flashed}</code>
                        <Button type="button" variant="outline" size="sm" onClick={() => navigator.clipboard?.writeText(flashed)}>
                            Copy
                        </Button>
                    </div>
                </div>
            )}
            <form onSubmit={create} noValidate className="mb-8 flex max-w-md items-end gap-2">
                <div className="grid flex-1 gap-2">
                    <Label htmlFor="token-name">Name</Label>
                    <Input id="token-name" value={name} onChange={(event) => setName(event.target.value)} aria-invalid={nameError !== undefined} />
                    {nameError && <p className="text-sm text-destructive">{nameError}</p>}
                </div>
                <Button type="submit">Create token</Button>
            </form>
            <Table>
                <TableHeader>
                    <TableRow>
                        <TableHead>Name</TableHead>
                        <TableHead>Team</TableHead>
                        <TableHead>Last used</TableHead>
                        <TableHead>Created</TableHead>
                        <TableHead />
                    </TableRow>
                </TableHeader>
                <TableBody>
                    {tokens.map((token) => (
                        <TableRow key={token.id}>
                            <TableCell>{token.name}</TableCell>
                            <TableCell>{token.team ?? '—'}</TableCell>
                            <TableCell>{when(token.last_used_at)}</TableCell>
                            <TableCell>{when(token.created_at)}</TableCell>
                            <TableCell className="text-right">
                                <RevokeButton token={token} url={url} />
                            </TableCell>
                        </TableRow>
                    ))}
                </TableBody>
            </Table>
        </PanelLayout>
    );
}
