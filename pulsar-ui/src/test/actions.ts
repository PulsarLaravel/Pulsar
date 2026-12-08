import type { ResourceAction } from '@/protocol';

const visibility = { index: false, detail: false, form: true };

export const checkOut: ResourceAction = {
    key: 'check-out',
    label: 'Check out',
    bulk: false,
    destructive: false,
    confirm: null,
    fields: [
        { attribute: 'odometer', label: 'Odometer', component: 'number', required: true, sortable: true, min: 0, visibility },
        { attribute: 'fuel', label: 'Fuel', component: 'number', required: true, sortable: true, min: 0, max: 100, visibility },
        { attribute: 'notes', label: 'Notes', component: 'text', required: false, sortable: true, max: 500, visibility },
    ],
};

export const checkIn: ResourceAction = { ...checkOut, key: 'check-in', label: 'Check in' };

export const cancel: ResourceAction = {
    key: 'cancel',
    label: 'Cancel',
    bulk: true,
    destructive: true,
    confirm: 'Cancel the selected reservations?',
    fields: [],
};

export const archive: ResourceAction = { key: 'archive', label: 'Archive', bulk: true, destructive: false, confirm: null, fields: [] };

export const retire: ResourceAction = { ...archive, key: 'retire', label: 'Retire' };
