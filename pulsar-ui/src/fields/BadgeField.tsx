import { Badge } from '@/components/ui/badge';

import { blank, type DisplayProps, Empty } from './types';

function Display({ field, value }: DisplayProps) {
    if (blank(value)) {
        return <Empty />;
    }

    const text = String(value);

    return <Badge variant={field.map?.[text] ?? 'neutral'}>{text.charAt(0).toUpperCase() + text.slice(1)}</Badge>;
}

export const BadgeField = { Index: Display, Detail: Display };
