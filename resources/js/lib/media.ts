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
    crop_url?: string | null;
    credit: { name: string; url: string } | null;
    icon: IconName;
    created_at: string;
}

export function needsDescription(item: MediaItem): boolean {
    if (item.type !== 'image') {
        return false;
    }

    const text = item.alt_text?.trim() ?? '';
    const isFileName = text === (item.filename ?? '').replace(/\.[^.]+$/, '') && /^\S+$|[\d_]/.test(text);

    return text === '' || isFileName;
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
    pendingFiles: File[];
}

export const mediaLibrary = reactive<LibraryRequest>({
    open: false,
    gallery: true,
    types: [],
    max: 50,
    selected: [],
    private: false,
    resolve: null,
    pendingFiles: [],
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

export function uploadToLibrary(files: File[]): void {
    if (!mediaLibrary.open) {
        openMediaGallery();
    }

    mediaLibrary.pendingFiles = files;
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

export interface CropValues {
    crop_w: number;
    crop_h: number;
    crop_x: number;
    crop_y: number;
    w?: number | null;
    h?: number | null;
    q?: number;
    fm?: string;
}

export interface CropVariant {
    label: string;
    w?: number;
    h?: number;
    ratio?: number;
    q?: number;
    fm?: string;
}

export interface MediaValue extends MediaItem {
    source?: string;
    crop: Record<string, CropValues>;
    metadata: { caption?: string; alt?: string };
}

export const defaultCrops: Record<string, CropVariant> = { default: { label: 'Default', w: 1200, h: 800 } };

export const ogImageCrops: Record<string, CropVariant> = {
    desktop: { label: 'Desktop', w: 1200, h: 700 },
    mobile: { label: 'Mobile', w: 800, h: 800 },
};

export function toMediaValue(item: MediaItem, previous?: MediaValue): MediaValue {
    return {
        ...item,
        crop: previous?.crop ?? {},
        metadata: previous?.metadata ?? {},
    };
}

export type LocalizedMedia = Record<string, Record<string, MediaValue[]>>;

export function attachmentPayload(item: MediaValue) {
    return { id: item.id, crop: item.crop, metadata: item.metadata };
}

export function mediaPayload(media: LocalizedMedia) {
    return Object.fromEntries(
        Object.entries(media).map(([role, localized]) => [
            role,
            Object.fromEntries(
                Object.entries(localized).map(([locale, items]) => [locale, items.map(attachmentPayload)]),
            ),
        ]),
    );
}

export function mediaFieldKinds(type: string): MediaKind[] | null {
    const kinds: Record<string, MediaKind[]> = {
        photo: ['image'],
        video: ['video'],
        audio: ['audio'],
        document: ['document'],
        'media-gallery': ['image', 'video'],
    };

    return kinds[type] ?? null;
}

export function layoutPayload<T extends { backgroundImage: MediaValue | null }>(layout: T) {
    return {
        ...layout,
        backgroundImage: layout.backgroundImage ? attachmentPayload(layout.backgroundImage) : null,
    };
}

export const photoCrops: Record<string, CropVariant> = {
    desktop: { label: 'Desktop', q: 80, fm: 'jpg' },
    mobile: { label: 'Mobile', w: 1080, h: 1350, q: 80, fm: 'jpg' },
};

export const squareCrops: Record<string, CropVariant> = { default: { label: 'Square', w: 400, h: 400 } };
