import { type ClassValue, clsx } from 'clsx';
import { twMerge } from 'tailwind-merge';

export function formatCount(value: number) {
    return value.toLocaleString('en-US');
}

export function cn(...inputs: ClassValue[]) {
    return twMerge(clsx(inputs));
}
