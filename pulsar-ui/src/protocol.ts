export type LoginProps = SharedProps;
export type DashboardProps = SharedProps;
export type ResourceIndexProps = SharedProps & {
    resource: ResourceMeta;
    fields: FieldDescriptors;
    rows: ResourceRow[];
    pagination: Pagination;
    search: string;
};
export type FieldDescriptors = FieldDescriptor[];
export type FieldValue = string | number | boolean | null;
export type ResourceDetailProps = SharedProps & {
    resource: ResourceMeta;
    fields: FieldDescriptors;
    record: ResourceRecord;
};
export type ResourceFormProps = SharedProps & {
    resource: ResourceMeta;
    mode: 'create' | 'edit';
    fields: FieldDescriptors;
    values: FieldValues;
    action: FormAction;
};

export interface Protocol {
    login?: LoginProps;
    dashboard?: DashboardProps;
    'resource-index'?: ResourceIndexProps;
    'resource-detail'?: ResourceDetailProps;
    'resource-form'?: ResourceFormProps;
}
export interface SharedProps {
    panel: PanelInfo;
    auth: Auth;
    navigation: NavigationItem[];
    errors?: ValidationErrors;
    [k: string]: unknown;
}
export interface PanelInfo {
    name: string;
    path: string;
}
export interface Auth {
    user: null | PanelUser;
}
export interface PanelUser {
    id: number;
    name: string;
    email: string;
}
export interface NavigationItem {
    key: string;
    label: string;
    href: string;
}
export interface ValidationErrors {
    [k: string]: string;
}
export interface ResourceMeta {
    key: string;
    label: string;
    singular_label: string;
    can_create: boolean;
}
export interface FieldDescriptor {
    attribute: string;
    label: string;
    component: 'text' | 'number' | 'select' | 'datetime' | 'date';
    required: boolean;
    min?: number;
    max?: number;
    suffix?: string;
    grouped?: boolean;
    options?: FieldOption[];
    visibility: {
        index: boolean;
        detail: boolean;
        form: boolean;
    };
}
export interface FieldOption {
    value: string | number;
    label: string;
}
export interface ResourceRow {
    id: number;
    values: FieldValues;
    can: {
        view: boolean;
        update: boolean;
        delete: boolean;
    };
}
export interface FieldValues {
    [k: string]: FieldValue;
}
export interface Pagination {
    page: number;
    per_page: number;
    total: number;
    last_page: number;
}
export interface ResourceRecord {
    id: number;
    values: FieldValues;
    can: {
        update: boolean;
        delete: boolean;
    };
}
export interface FormAction {
    method: 'post' | 'put';
    url: string;
}
