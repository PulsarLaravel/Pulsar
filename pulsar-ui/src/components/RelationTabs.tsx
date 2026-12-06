import { useId, useState } from 'react';

import { RelationTable, RelationToolbar, relationProp } from '@/components/RelationCard';
import { RelationLoading, RelationShell, storedValue } from '@/components/RelationShell';
import { cn } from '@/lib/utils';
import type { FieldDescriptor, RelationIndex } from '@/protocol';

type RelationTabsProps = {
    panelPath: string;
    resourceKey: string;
    name: string;
    fields: [FieldDescriptor, ...FieldDescriptor[]];
    relations: Record<string, RelationIndex>;
    loaded: string[];
};

export function RelationTabs({ panelPath, resourceKey, name, fields, relations, loaded }: RelationTabsProps) {
    const tabsId = useId();
    const [first] = fields;
    const activeKey = `pulsar:tabs:${resourceKey}:${name}`;
    const [chosen, setChosen] = useState(() => storedValue(activeKey));
    const active = fields.find((field) => field.attribute === chosen) ?? first;
    const relation = relations[active.attribute];
    const deferred = active.attribute === first.attribute && first.collapsed !== true;
    const lazyProp = loaded.includes(active.attribute) || deferred
        ? null
        : relationProp(active.attribute);
    const tabId = (field: FieldDescriptor) => `${tabsId}-${field.attribute}`;

    function choose(field: FieldDescriptor) {
        setChosen(field.attribute);
        window.localStorage.setItem(activeKey, field.attribute);
    }

    const tablist = (
        <div role="tablist" aria-label={name} className="flex items-center gap-1">
            {fields.map((field) => {
                const selected = field.attribute === active.attribute;
                const total = relations[field.attribute]?.pagination.total;

                return (
                    <button
                        key={field.attribute}
                        id={tabId(field)}
                        type="button"
                        role="tab"
                        aria-selected={selected}
                        onClick={() => choose(field)}
                        className={cn(
                            'rounded-md px-2 py-0.5 text-[13px]',
                            selected
                                ? 'bg-background font-medium shadow-xs ring-1 ring-border'
                                : 'text-muted-foreground hover:text-foreground',
                        )}
                    >
                        {field.label}
                        {total !== undefined && <span className="ml-1 text-muted-foreground">{` ${total}`}</span>}
                    </button>
                );
            })}
        </div>
    );

    return (
        <RelationShell
            storageKey={`pulsar:relations:${resourceKey}:${name}`}
            label={name}
            startOpen={first.collapsed !== true}
            lazyProp={lazyProp}
            header={tablist}
            toolbar={relation && <RelationToolbar attribute={active.attribute} label={active.label} relation={relation} />}
        >
            <div role="tabpanel" aria-labelledby={tabId(active)}>
                {relation
                    ? <RelationTable panelPath={panelPath} attribute={active.attribute} relation={relation} />
                    : <RelationLoading label={active.label} />}
            </div>
        </RelationShell>
    );
}
