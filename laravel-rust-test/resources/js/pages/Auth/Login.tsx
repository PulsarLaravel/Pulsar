import { Form } from '@inertiajs/react';

export default function Login() {
    return (
        <main className="flex min-h-screen items-center justify-center bg-neutral-50 p-6">
            <Form
                action="/login"
                method="post"
                className="flex w-full max-w-sm flex-col gap-4 rounded-lg border bg-white p-6"
            >
                {({ errors, processing }) => (
                    <>
                        <h1 className="text-lg font-semibold">Sign in</h1>
                        <label className="flex flex-col gap-1 text-sm">
                            Email
                            <input name="email" type="email" className="rounded border px-3 py-2" required />
                        </label>
                        {errors.email && <p className="text-sm text-red-600">{errors.email}</p>}
                        <label className="flex flex-col gap-1 text-sm">
                            Password
                            <input name="password" type="password" className="rounded border px-3 py-2" required />
                        </label>
                        <button
                            type="submit"
                            disabled={processing}
                            className="rounded bg-neutral-900 px-3 py-2 text-sm font-medium text-white"
                        >
                            Sign in
                        </button>
                    </>
                )}
            </Form>
        </main>
    );
}
