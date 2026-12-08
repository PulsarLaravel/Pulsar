export type LoginProps = SharedProps;
export type DashboardProps = SharedProps & {
    dashboard: null | DashboardMeta;
    dashboards: DashboardLink[];
    metrics: Metric[];
};
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "metric".
 */
export type Metric = ValueMetric | TrendMetric | PartitionMetric | ProgressMetric;
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "ranges".
 */
export type MetricRanges = MetricRange[];
export type ResourceIndexProps = SharedProps & {
    resource: ResourceMeta;
    fields: FieldDescriptors;
    rows: ResourceRow[];
    pagination: Pagination;
    search: string;
    sort: Sort;
    filters: Filter[];
    lenses: LensLink[];
    actions: ResourceActions;
    /**
     * Base URL for downloads; append /csv or /xlsx and the index query. Null without the spreadsheet integration.
     */
    export_url: string | null;
    /**
     * Where to POST a CSV or XLSX file as multipart field file. Null without the integration or when create is refused.
     */
    import_url: string | null;
    breadcrumbs: Breadcrumbs;
};
export type FieldDescriptor = {
    attribute: string;
    label: string;
    component:
        | 'text'
        | 'number'
        | 'select'
        | 'datetime'
        | 'date'
        | 'belongs_to'
        | 'has_many'
        | 'morph_to'
        | 'morph_many'
        | 'badge'
        | 'color'
        | 'decimal'
        | 'checklist'
        | 'markdown'
        | 'tags'
        | 'image'
        | 'images'
        | 'file'
        | 'url';
    required: boolean;
    /**
     * True when the column header can sort the index. False for kinds with no column (has_many, morph_many, morph_to, computed, file and media, tags) and when the resource turns it off.
     */
    sortable: boolean;
    min?: number | string;
    max?: number | string;
    suffix?: string;
    grouped?: boolean;
    options?: FieldOption[];
    resource?: string;
    locked?: boolean;
    /**
     * For belongs_to fields: the field links the record to its parent, which breadcrumbs follow.
     */
    parent?: boolean;
    types?: MorphTypeOption[];
    map?: {
        [k: string]: 'success' | 'info' | 'warning' | 'danger' | 'neutral';
    };
    places?: number;
    rendered?: boolean;
    accept?: string[];
    max_size?: number;
    max_files?: number;
    upload_url?: string;
    visibility: {
        index: boolean;
        detail: boolean;
        form: boolean;
    };
    /**
     * For url fields: text to show instead of the address.
     */
    link_text?: string | null;
    /**
     * For translatable fields: the languages, the default first. The detail and form values are then a map of language to text.
     *
     * @minItems 1
     */
    locales?: [string, ...string[]];
    /**
     * For relation cards (has_many, morph_many): the card starts collapsed and loads when opened.
     */
    collapsed?: boolean;
    /**
     * For relation cards: cards sharing a tab name render as one tabbed card.
     */
    tab?: string | null;
};
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "timestamp".
 */
export type Timestamp = string;
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "value".
 */
export type FieldValue =
    string | number | boolean | null | RelatedValue | MorphValue | (string | number)[] | MediaItem[] | Translations;
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "actionKeys".
 */
export type RunnableActions = string[];
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "filter".
 */
export type Filter =
    | {
          key: string;
          label: string;
          kind: 'select';
          options: FieldOption[];
          value: string | number | null;
      }
    | {
          key: string;
          label: string;
          kind: 'boolean';
          value: true | null;
      }
    | {
          key: string;
          label: string;
          kind: 'date_range';
          value: null | {
              from: string | null;
              to: string | null;
          };
      };
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "actions".
 */
export type ResourceActions = ResourceAction[];
/**
 * @minItems 1
 *
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "breadcrumbs".
 */
export type Breadcrumbs = [Breadcrumb, ...Breadcrumb[]];
export type FieldDescriptors = FieldDescriptor[];
export type ResourceDetailProps = SharedProps & {
    resource: ResourceMeta;
    fields: FieldDescriptors;
    record: ResourceRecord;
    relations?: RelationIndexes;
    actions: ResourceActions;
    breadcrumbs: Breadcrumbs;
};
export type ResourceFormProps = SharedProps & {
    resource: ResourceMeta;
    mode: 'create' | 'edit';
    fields: FieldDescriptors;
    values: FieldValues;
    action: FormAction;
    breadcrumbs: Breadcrumbs;
};
export type LensProps = ResourceIndexProps & {
    lens: {
        key: string;
        label: string;
    };
    breadcrumbs: Breadcrumbs;
};
export type TokensProps = SharedProps & {
    tokens: ApiToken[];
    /**
     * The absolute MCP endpoint URL to give an agent.
     */
    mcp_url: string;
};

export interface Protocol {
    login?: LoginProps;
    dashboard?: DashboardProps;
    'resource-index'?: ResourceIndexProps;
    'resource-detail'?: ResourceDetailProps;
    'resource-form'?: ResourceFormProps;
    lens?: LensProps;
    tokens?: TokensProps;
}
export interface SharedProps {
    panel: PanelInfo;
    auth: Auth;
    navigation: NavigationItem[];
    errors?: ValidationErrors;
    team: null | TeamContext;
    /**
     * The notification bell: where to fetch, the unread count and the poll interval; null for guests or when notifications are off.
     */
    notifications: null | PanelNotifications;
    [k: string]: unknown;
}
export interface PanelInfo {
    name: string;
    path: string;
    /**
     * The API tokens page, or null when MCP isn't enabled.
     */
    tokens_url: string | null;
    /**
     * The assistant's base URL, or null without an AI provider.
     */
    ai_url: string | null;
    /**
     * How the browser connects to Reverb for live props, or null when live props are off.
     */
    live: null | PanelLive;
}
export interface PanelLive {
    key: string;
    host: string;
    port: number;
    scheme: 'http' | 'https';
    auth_endpoint: string;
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
    /**
     * Dashboards first, then the app's resources, then the panel's own admin resources (roles, permissions, activity).
     */
    section: 'dashboards' | 'resources' | 'admin';
    /**
     * Resources sharing a group are listed under its name; null lists the resource on its own.
     */
    group: string | null;
    /**
     * A lucide icon name such as car or map-pin; the UI shows a monogram for null or a name it doesn't ship.
     */
    icon: string | null;
}
export interface ValidationErrors {
    [k: string]: string | string[];
}
export interface TeamContext {
    current: null | TeamOption;
    options: TeamOption1[];
}
export interface TeamOption {
    id: string;
    label: string;
}
export interface TeamOption1 {
    id: string;
    label: string;
}
export interface PanelNotifications {
    url: string;
    channel: string;
    unread: number;
    poll_seconds: number;
}
export interface DashboardMeta {
    key: string;
    label: string;
}
export interface DashboardLink {
    key: string;
    label: string;
    href: string;
}
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "valueMetric".
 */
export interface ValueMetric {
    key: string;
    label: string;
    kind: 'value';
    value: number;
    previous: number | null;
    range: number | null;
    ranges: MetricRanges;
}
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "range".
 */
export interface MetricRange {
    value: number;
    label: string;
}
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "trendMetric".
 */
export interface TrendMetric {
    key: string;
    label: string;
    kind: 'trend';
    points: TrendPoint[];
    total: number;
    range: number;
    ranges: MetricRanges;
}
export interface TrendPoint {
    date: string;
    value: number;
}
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "partitionMetric".
 */
export interface PartitionMetric {
    key: string;
    label: string;
    kind: 'partition';
    slices: PartitionSlice[];
}
export interface PartitionSlice {
    value: string | number;
    label: string;
    count: number;
}
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "progressMetric".
 */
export interface ProgressMetric {
    key: string;
    label: string;
    kind: 'progress';
    bars: ProgressBar[];
}
export interface ProgressBar {
    label: string;
    value: number;
    target: number;
}
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "resource".
 */
export interface ResourceMeta {
    key: string;
    label: string;
    singular_label: string;
    can_create: boolean;
}
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "option".
 */
export interface FieldOption {
    value: string | number;
    label: string;
    group?: string;
}
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "morphType".
 */
export interface MorphTypeOption {
    value: string;
    resource: string;
    label: string;
}
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "values".
 */
export interface FieldValues {
    [k: string]: FieldValue;
}
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "relatedValue".
 *
 * This interface was referenced by `Protocol`'s JSON-Schema
 * via the `definition` "relatedValue".
 */
export interface RelatedValue {
    id: number;
    title: string | null;
    href: null | string;
}
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "morphValue".
 *
 * This interface was referenced by `Protocol`'s JSON-Schema
 * via the `definition` "morphValue".
 */
export interface MorphValue {
    type: string;
    id: number;
    title: string | null;
    href: null | string;
}
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "row".
 */
export interface ResourceRow {
    id: number;
    values: FieldValues;
    can: {
        view: boolean;
        update: boolean;
        delete: boolean;
        actions: RunnableActions;
    };
}
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "pagination".
 */
export interface Pagination {
    page: number;
    per_page: number;
    total: number;
    last_page: number;
}
/**
 * The effective order of the rows: the sort the visitor chose, or the default order. label names it for people; default is true when it is the default order, not a chosen one. default_field and default_direction are the default order's first column and direction, always present; they equal field and direction when default is true.
 *
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "sort".
 */
export interface Sort {
    field: string;
    direction: 'asc' | 'desc';
    label: string;
    default: boolean;
    default_field: string;
    default_direction: 'asc' | 'desc';
}
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "relationIndex".
 */
export interface RelationIndex {
    resource: ResourceMeta;
    fields: FieldDescriptors;
    rows: ResourceRow[];
    pagination: Pagination;
    search: string;
    sort: Sort;
    create_href: null | string;
}
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "lensLink".
 */
export interface LensLink {
    key: string;
    label: string;
    href: string;
}
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "action".
 */
export interface ResourceAction {
    key: string;
    label: string;
    bulk: boolean;
    destructive: boolean;
    confirm: string | null;
    fields: FieldDescriptors;
}
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "mediaItem".
 */
export interface MediaItem {
    id: number;
    name: string;
    size: number;
    mime_type: string;
    url: string;
    thumbnail_url: string | null;
}
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "translations".
 */
export interface Translations {
    [k: string]: string;
}
/**
 * This interface was referenced by `undefined`'s JSON-Schema
 * via the `definition` "breadcrumb".
 */
export interface Breadcrumb {
    label: string;
    href: string | null;
}
export interface ResourceRecord {
    id: number;
    title: string;
    values: FieldValues;
    can: {
        update: boolean;
        delete: boolean;
        actions: RunnableActions;
    };
}
export interface RelationIndexes {
    [k: string]: RelationIndex;
}
export interface FormAction {
    method: 'post' | 'put';
    url: string;
}
export interface ApiToken {
    id: number;
    name: string;
    team: string | null;
    last_used_at: Timestamp | null;
    created_at: Timestamp;
}
/**
 * The answer to GET {p}/notifications: the signed-in user's newest 50 notifications.
 *
 * This interface was referenced by `Protocol`'s JSON-Schema
 * via the `definition` "notificationList".
 */
export interface NotificationList {
    unread: number;
    notifications: PanelNotification[];
}
/**
 * This interface was referenced by `NotificationList`'s JSON-Schema
 * via the `definition` "notification".
 *
 * This interface was referenced by `Protocol`'s JSON-Schema
 * via the `definition` "notification".
 */
export interface PanelNotification {
    /**
     * A UUID.
     */
    id: string;
    message: string;
    icon: string;
    type: 'info' | 'success' | 'warning' | 'error';
    action: null | PanelNotificationAction;
    team: null | PanelNotificationTeam;
    read: boolean;
    created_at: Timestamp;
}
export interface PanelNotificationAction {
    label: string;
    url: string;
    new_tab: boolean;
}
export interface PanelNotificationTeam {
    id: string;
    label: string;
}
