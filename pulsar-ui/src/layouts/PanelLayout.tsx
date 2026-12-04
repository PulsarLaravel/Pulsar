import { Head, Link, router, usePage } from '@inertiajs/react';
import { type ReactNode, useEffect } from 'react';
import { toast } from 'sonner';

import { Button } from '@/components/ui/button';
import { Toaster } from '@/components/ui/sonner';
import type { SharedProps } from '@/protocol';

export default function PanelLayout({ title, children }: { title: string; children: ReactNode }) {
    const page = usePage<SharedProps>();
    const { panel, auth, navigation } = page.props;
    const flashed = page.flash?.toast;

    useEffect(() => {
        if (typeof flashed === 'string') {
            toast(flashed);
        }
    }, [flashed]);

    return (
        <div className="flex min-h-screen bg-background">
            <Head title={`${title} · ${panel.name}`} />
            <aside className="flex w-60 shrink-0 flex-col border-r bg-sidebar p-4">
                <Link href={panel.path} className="mb-6 text-lg font-semibold">
                    {panel.name}
                </Link>
                <nav className="flex flex-col gap-1">
                    {navigation.map((item) => (
                        <Link key={item.key} href={item.href} className="rounded-md px-3 py-2 text-sm hover:bg-sidebar-accent">
                            {item.label}
                        </Link>
                    ))}
                </nav>
                {auth.user && (
                    <div className="mt-auto flex flex-col gap-2 border-t pt-4 text-sm">
                        <span className="font-medium">{auth.user.name}</span>
                        <Button variant="outline" size="sm" onClick={() => router.post(`${panel.path}/logout`)}>
                            Sign out
                        </Button>
                    </div>
                )}
            </aside>
            <main className="flex-1 p-8">
                <h1 className="mb-6 text-2xl font-semibold">{title}</h1>
                {children}
            </main>
            <Toaster />
        </div>
    );
}
