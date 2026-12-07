import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';

type HelloProps = {
    message: string;
    user: { name: string };
};

export default function Hello({ message, user }: HelloProps) {
    return (
        <main className="flex min-h-screen items-center justify-center bg-canvas p-6">
            <Card className="w-full max-w-md">
                <CardHeader>
                    <CardTitle>{message}</CardTitle>
                </CardHeader>
                <CardContent className="text-sm text-muted-foreground">
                    Signed in as <span className="font-medium text-foreground">{user.name}</span>
                </CardContent>
            </Card>
        </main>
    );
}
