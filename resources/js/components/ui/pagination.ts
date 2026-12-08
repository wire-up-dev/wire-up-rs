export interface PaginatorLink {
    url: string | null;
    label: string;
    page?: number | null;
    active: boolean;
}

export interface Paginator<T = unknown> {
    current_page: number;
    data: T[];
    from: number | null;
    to: number | null;
    total?: number;
    last_page?: number;
    per_page: number;
    prev_page_url: string | null;
    next_page_url: string | null;
    links?: PaginatorLink[];
}
