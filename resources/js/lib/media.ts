import { reactive } from 'vue';
import type { IconName } from '@/components/ui/icons';

export type MediaKind = 'audio' | 'document' | 'image' | 'video';

export interface MediaItem {
    id: number;
    type: MediaKind;
    filename: string | null;
    alt_text: string | null;
    mime_type: string | null;
    size: number | null;
    width: number | null;
    height: number | null;
    duration: number | null;
    is_private: boolean;
    url: string;
    thumbnail_url: string | null;
    preview_url: string | null;
    icon: IconName;
    created_at: string;
}

export interface MediaLibraryOptions {
    types?: MediaKind[];
    max?: number;
    selected?: MediaItem[];
    private?: boolean;
}

interface LibraryRequest {
    open: boolean;
    gallery: boolean;
    types: MediaKind[];
    max: number;
    selected: MediaItem[];
    private: boolean;
    resolve: ((media: MediaItem[] | null) => void) | null;
}

export const mediaLibrary = reactive<LibraryRequest>({
    open: false,
    gallery: true,
    types: [],
    max: 50,
    selected: [],
    private: false,
    resolve: null,
});

export function selectMedia(options: MediaLibraryOptions = {}): Promise<MediaItem[] | null> {
    mediaLibrary.resolve?.(null);

    return new Promise((resolve) => {
        Object.assign(mediaLibrary, {
            open: true,
            gallery: false,
            types: options.types ?? [],
            max: options.max ?? 1,
            selected: options.selected ?? [],
            private: options.private ?? false,
            resolve,
        });
    });
}

export function openMediaGallery(): void {
    mediaLibrary.resolve?.(null);

    Object.assign(mediaLibrary, {
        open: true,
        gallery: true,
        types: [],
        max: 50,
        selected: [],
        private: false,
        resolve: null,
    });
}

export function closeMediaLibrary(media: MediaItem[] | null = null): void {
    mediaLibrary.resolve?.(media);
    mediaLibrary.resolve = null;
    mediaLibrary.open = false;
}

export function readableSize(bytes: number): string {
    const units = ['B', 'KB', 'MB', 'GB', 'TB'];
    let size = bytes;
    let unit = 0;

    while (size >= 1024 && unit < units.length - 1) {
        size /= 1024;
        unit++;
    }

    return `${Math.round(size)} ${units[unit]}`;
}

export function readableDuration(seconds: number): string {
    return [Math.floor(seconds / 3600), Math.floor((seconds % 3600) / 60), seconds % 60]
        .map((part) => String(part).padStart(2, '0'))
        .join(':');
}

export const kindLabels: Record<MediaKind, string> = {
    audio: 'Audio',
    document: 'Document',
    image: 'Image',
    video: 'Video',
};
