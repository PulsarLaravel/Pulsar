import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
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

type FilterBarProps = {
    filters: Filter[];
    onChange: (params: Params) => void;
};

export function FilterBar({ filters, onChange }: FilterBarProps) {
    if (filters.length === 0) {
        return null;
    }
    const current = filterParams(filters);
    const change = (name: string, value: string) => onChange(withParam(current, name, value));
    const active = Object.keys(current).length > 0;

    return (
        <div className="mb-4 flex flex-wrap items-end gap-4" role="group" aria-label="Filters">
            {filters.map((filter) => {
                const id = `filter-${filter.key}`;
                const name = `filter_${filter.key}`;
                if (filter.kind === 'boolean') {
                    return (
                        <div key={filter.key} className="flex h-9 items-center gap-2">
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
                        <fieldset key={filter.key} className="flex flex-col gap-1">
                            <legend className="text-sm font-medium">{filter.label}</legend>
                            <div className="flex gap-2">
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
                            </div>
                        </fieldset>
                    );
                }

                return (
                    <div key={filter.key} className="flex min-w-40 flex-col gap-1">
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
            })}
            {active && (
                <Button type="button" variant="ghost" onClick={() => onChange({})}>
                    Clear filters
                </Button>
            )}
        </div>
    );
}
