import { ActionButton, actionUrl } from '@/components/ActionDialog';
import type { ResourceAction, ResourceRow } from '@/protocol';

type BulkActionsProps = {
    panelPath: string;
    resourceKey: string;
    actions: ResourceAction[];
    selected: ResourceRow[];
    onDone: () => void;
};

export function BulkActions({ panelPath, resourceKey, actions, selected, onDone }: BulkActionsProps) {
    if (selected.length === 0) {
        return null;
    }
    const ids = selected.map((row) => row.id);
    const runnable = actions.filter((action) => action.bulk && selected.some((row) => row.can.actions.includes(action.key)));

    return (
        <div role="region" aria-label="Selected rows" className="mb-4 flex items-center gap-3 rounded-md border bg-muted/40 px-4 py-2 text-sm">
            <span>{selected.length} selected</span>
            {runnable.map((action) => (
                <ActionButton key={action.key} action={action} url={actionUrl(panelPath, resourceKey, action.key)} ids={ids} size="sm" onDone={onDone} />
            ))}
        </div>
    );
}
