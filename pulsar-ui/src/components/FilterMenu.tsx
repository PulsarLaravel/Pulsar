import { FunnelIcon } from 'lucide-react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import type { Filter } from '@/protocol';

type Params = Record<string, string>;

export function filterParams(filters: Filter[]): Params {
    const params: Params = {};
    for (const filter of filters) {
        if (filter.value === null) {
            continue;
        }
        const name = `filter_${filter.key}`;
        if (filter.kind === 'boolean') {
            params[name] = '1';
            continue;
        }
        if (filter.kind === 'date_range') {
            if (filter.value.from) {
                params[`${name}_from`] = filter.value.from;
            }
            if (filter.value.to) {
                params[`${name}_to`] = filter.value.to;
            }
            continue;
        }
        params[name] = String(filter.value);
    }

    return params;
}

function withParam(params: Params, name: string, value: string): Params {
    const next = { ...params };
    delete next[name];
    if (value !== '') {
        next[name] = value;
    }

    return next;
}

type FilterMenuProps = {
    filters: Filter[];
    onChange: (params: Params) => void;
};

function activeCount(filters: Filter[]) {
    return filters.filter((filter) => filter.value !== null).length;
}

export function FilterMenu({ filters, onChange }: FilterMenuProps) {
    if (filters.length === 0) {
        return null;
    }
    const current = filterParams(filters);
    const change = (name: string, value: string) => onChange(withParam(current, name, value));
    const count = activeCount(filters);
    const label = count > 0
        ? `Filters, ${count} active`
        : 'Filters';

    return (
        <Popover>
            <PopoverTrigger asChild>
                <Button type="button" variant="outline" aria-label={label} className="shrink-0">
                    <FunnelIcon aria-hidden="true" className="size-4" />
                    {count > 0 && (
                        <span className="rounded-full bg-primary px-1.5 text-xs font-medium text-primary-foreground">{count}</span>
                    )}
                </Button>
            </PopoverTrigger>
            <PopoverContent align="start" className="w-72 p-0">
                <div className="flex items-center justify-between border-b px-4 py-2">
                    <span className="text-sm font-medium">Filters</span>
                    {count > 0 && (
                        <Button type="button" variant="ghost" size="sm" onClick={() => onChange({})}>
                            Reset filters
                        </Button>
                    )}
                </div>
                <div className="grid gap-4 p-4" role="group" aria-label="Filters">
                    {filters.map((filter) => (
                        <FilterControl key={filter.key} filter={filter} change={change} />
                    ))}
                </div>
            </PopoverContent>
        </Popover>
    );
}

function FilterControl({ filter, change }: { filter: Filter; change: (name: string, value: string) => void }) {
    const id = `filter-${filter.key}`;
    const name = `filter_${filter.key}`;
    if (filter.kind === 'boolean') {
        return (
            <div className="flex items-center gap-2">
                <input
                    id={id}
                    type="checkbox"
                    checked={filter.value === true}
                    onChange={(event) => change(name, event.currentTarget.checked ? '1' : '')}
                />
                <Label htmlFor={id}>{filter.label}</Label>
            </div>
        );
    }
    if (filter.kind === 'date_range') {
        return (
            <fieldset className="grid gap-1">
                <legend className="mb-1 text-sm font-medium">{filter.label}</legend>
                <Input
                    type="date"
                    aria-label={`${filter.label} from`}
                    defaultValue={filter.value?.from ?? ''}
                    onChange={(event) => change(`${name}_from`, event.currentTarget.value)}
                />
                <Input
                    type="date"
                    aria-label={`${filter.label} to`}
                    defaultValue={filter.value?.to ?? ''}
                    onChange={(event) => change(`${name}_to`, event.currentTarget.value)}
                />
            </fieldset>
        );
    }

    return (
        <div className="grid gap-1">
            <Label htmlFor={id}>{filter.label}</Label>
            <NativeSelect
                id={id}
                value={filter.value === null ? '' : String(filter.value)}
                onChange={(event) => change(name, event.currentTarget.value)}
            >
                <option value="">Any</option>
                {filter.options.map((option) => (
                    <option key={String(option.value)} value={String(option.value)}>
                        {option.label}
                    </option>
                ))}
            </NativeSelect>
        </div>
    );
}
