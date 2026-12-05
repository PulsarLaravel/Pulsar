export function firstError(error: string | string[] | undefined): string | undefined {
    if (Array.isArray(error)) {
        return error[0];
    }

    return error;
}
