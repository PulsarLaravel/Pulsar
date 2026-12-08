import { Button } from '@/components/ui/button';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { filterParams } from '@/components/FilterMenu';
import { sortParams, type SortRequest } from '@/lib/sort';
import type { Filter } from '@/protocol';

export function exportUrl(base: string, format: 'csv' | 'xlsx', search: string, filters: Filter[], sort: SortRequest = null) {
    const params = new URLSearchParams();
    if (search !== '') {
        params.set('search', search);
    }
    for (const [name, value] of Object.entries(filterParams(filters))) {
        params.set(name, value);
    }
    const order = sortParams(sort);
    if (order) {
        params.set('sort', order.field);
        params.set('direction', order.direction);
    }

    return `${base}/${format}?${params}`;
}

type ExportMenuProps = {
    url: string;
    search: string;
    filters: Filter[];
    sort?: SortRequest;
};

export function ExportMenu({ url, search, filters, sort = null }: ExportMenuProps) {
    return (
        <Popover>
            <PopoverTrigger asChild>
                <Button type="button" variant="outline">
                    Export
                </Button>
            </PopoverTrigger>
            <PopoverContent align="end" className="grid w-40 gap-1 p-2">
                <a href={exportUrl(url, 'csv', search, filters, sort)} className="rounded px-2 py-1.5 text-sm hover:bg-muted">
                    CSV
                </a>
                <a href={exportUrl(url, 'xlsx', search, filters, sort)} className="rounded px-2 py-1.5 text-sm hover:bg-muted">
                    Excel
                </a>
            </PopoverContent>
        </Popover>
    );
}
