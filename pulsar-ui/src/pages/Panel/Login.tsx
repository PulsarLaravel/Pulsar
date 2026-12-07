import { Form, Head } from '@inertiajs/react';

import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import type { LoginProps } from '@/protocol';

export default function Login({ panel, errors = {} }: LoginProps) {
    return (
        <div className="flex min-h-screen items-center justify-center bg-muted p-6 dark:bg-canvas">
            <Head title={`Sign in · ${panel.name}`} />
            <Card className="w-full max-w-sm">
                <CardHeader>
                    <CardTitle className="text-xl">{panel.name}</CardTitle>
                </CardHeader>
                <CardContent>
                    <Form action={`${panel.path}/login`} method="post" resetOnError={['password']} className="grid gap-4">
                        {({ processing }) => (
                            <>
                                <div className="grid gap-2">
                                    <Label htmlFor="email">Email</Label>
                                    <Input
                                        id="email"
                                        name="email"
                                        type="email"
                                        autoComplete="username"
                                        autoFocus
                                        required
                                        aria-invalid={Boolean(errors.email)}
                                    />
                                    {errors.email && <p className="text-sm text-destructive">{errors.email}</p>}
                                </div>
                                <div className="grid gap-2">
                                    <Label htmlFor="password">Password</Label>
                                    <Input id="password" name="password" type="password" autoComplete="current-password" required />
                                </div>
                                <Label htmlFor="remember" className="font-normal">
                                    <input id="remember" name="remember" type="checkbox" value="1" />
                                    Remember me
                                </Label>
                                <Button type="submit" disabled={processing}>
                                    Sign in
                                </Button>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
        </div>
    );
}
