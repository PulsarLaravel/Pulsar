export type Staged = { token: string; name: string; size: number; mime_type: string };

const FAILED = 'The upload failed.';

function xsrfToken() {
    const cookie = document.cookie
        .split('; ')
        .find((entry) => entry.startsWith('XSRF-TOKEN='));
    if (!cookie) {
        return '';
    }

    return decodeURIComponent(cookie.slice('XSRF-TOKEN='.length));
}

async function rejection(response: Response) {
    if (response.status !== 422) {
        return new Error(FAILED);
    }
    const body = await response.json().catch(() => ({}));
    const message = body?.errors?.file;

    return new Error(typeof message === 'string'
        ? message
        : FAILED);
}

export async function upload(url: string, file: File): Promise<Staged> {
    const body = new FormData();
    body.append('file', file);
    const response = await fetch(url, {
        method: 'POST',
        body,
        credentials: 'same-origin',
        headers: { 'Accept': 'application/json', 'X-XSRF-TOKEN': xsrfToken() },
    });
    if (!response.ok) {
        throw await rejection(response);
    }

    return response.json();
}

export function formatSize(bytes: number) {
    if (bytes < 1024) {
        return `${bytes} B`;
    }
    if (bytes < 1024 * 1024) {
        return `${(bytes / 1024).toFixed(1)} KB`;
    }

    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
