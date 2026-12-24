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
