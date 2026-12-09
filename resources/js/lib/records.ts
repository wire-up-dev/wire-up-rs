import { reactive } from 'vue';
import { getJson } from '@/lib/http';

export interface RecordSummary {
    id: string;
    title: string;
    thumbnail: string | null;
    details: string;
    status: { label: string; color: string };
}

export interface RecordLibraryPage {
    name: string;
    items: RecordSummary[];
    has_more: boolean;
}

export interface RecordLibraryOptions {
    recordTypeId: number;
    max?: number;
    selected?: string[];
    exclude?: number | null;
}

interface LibraryRequest {
    open: boolean;
    recordTypeId: number | null;
    max: number;
    selected: string[];
    exclude: number | null;
    resolve: ((ids: string[] | null) => void) | null;
}

export const recordLibrary = reactive<LibraryRequest>({
    open: false,
    recordTypeId: null,
    max: 30,
    selected: [],
    exclude: null,
    resolve: null,
});

export function selectRecords(options: RecordLibraryOptions): Promise<string[] | null> {
    recordLibrary.resolve?.(null);

    return new Promise((resolve) => {
        Object.assign(recordLibrary, {
            open: true,
            recordTypeId: options.recordTypeId,
            max: Math.max(1, options.max ?? 30),
            selected: [...(options.selected ?? [])],
            exclude: options.exclude ?? null,
            resolve,
        });
    });
}

export function closeRecordLibrary(ids: string[] | null = null): void {
    recordLibrary.resolve?.(ids);
    recordLibrary.resolve = null;
    recordLibrary.open = false;
}

export function libraryUrl(recordTypeId: number, params: Record<string, string | number>): string {
    const query = new URLSearchParams({ type: String(recordTypeId) });

    for (const [key, value] of Object.entries(params)) {
        query.set(key, String(value));
    }

    return `/admin/record-library?${query.toString()}`;
}

export function fetchRecords(recordTypeId: number, ids: string[]): Promise<RecordLibraryPage> {
    return getJson<RecordLibraryPage>(libraryUrl(recordTypeId, { ids: ids.join(',') }));
}
