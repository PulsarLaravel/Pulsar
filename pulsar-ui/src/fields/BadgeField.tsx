import type { BadgeVariant } from '@/components/ui/badge';

import { blank, type DisplayProps, Empty } from './types';

const dots: Record<BadgeVariant, string> = {
    success: 'bg-emerald-500',
    info: 'bg-sky-500',
    warning: 'bg-amber-500',
    danger: 'bg-red-500',
    neutral: 'bg-zinc-400',
};

function Display({ field, value }: DisplayProps) {
    if (blank(value)) {
        return <Empty />;
    }

    const text = String(value);

    const variant = field.map?.[text] ?? 'neutral';

    return (
        <span data-slot="badge" data-variant={variant} className="inline-flex items-center gap-2 text-[13px] whitespace-nowrap">
            <span aria-hidden="true" className={`size-2 rounded-[2px] ${dots[variant]}`} />
            {text.charAt(0).toUpperCase() + text.slice(1)}
        </span>
    );
}

export const BadgeField = { Index: Display, Detail: Display };
