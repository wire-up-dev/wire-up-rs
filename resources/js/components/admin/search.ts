import type { IconName } from '@/components/ui';

export interface SearchItem {
    label: string;
    description: string;
    icon: IconName;
    url: string;
    keywords?: string;
}

export interface SearchGroup {
    heading: string;
    items: SearchItem[];
}

export type SearchProvider = (query: string) => SearchGroup[] | Promise<SearchGroup[]>;

export function matchesQuery(item: SearchItem, query: string): boolean {
    const haystack = `${item.label} ${item.description} ${item.keywords ?? ''}`.toLowerCase();

    return haystack.includes(query.toLowerCase());
}
