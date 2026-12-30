import { reactive } from 'vue';
import type { BlockTypeOption } from '@/lib/blocks';

export type Translated = Record<string, string | null> | unknown[] | null | undefined;

export const openItems = reactive(new Set<string>());

export type BlockItem = { id?: string };

export interface BlockOptions {
    record_types: { id: number; name: string; admin_only: boolean; fields: { key: string; label: string }[] }[];
    categories: { id: number; name: string }[];
    pages: { value: string; label: string }[];
    services: { id: number; title: string }[];
    newsletter_connected: boolean;
    bookings_ready: boolean;
    header_bg: string;
    icons: string[];
}

export interface BlockFormProps {
    locale: string;
    multiLocale: boolean;
    options: BlockOptions;
    blockType: BlockTypeOption;
}

function isObject(value: unknown): value is Record<string, unknown> {
    return value !== null && typeof value === 'object' && !Array.isArray(value);
}

export function fieldValue(target: Record<string, unknown>, path: string): unknown {
    return path.split('.').reduce<unknown>((value, key) => (isObject(value) ? value[key] : undefined), target);
}

export function translatedText(value: unknown, locale: string): string {
    const text = isObject(value) ? value[locale] : undefined;

    return typeof text === 'string' || typeof text === 'number' ? String(text) : '';
}

export function fieldText(target: Record<string, unknown>, path: string, locale: string): string {
    return translatedText(fieldValue(target, path), locale);
}

export function setFieldValue(target: Record<string, unknown>, field: string, value: unknown): void {
    target[field] = value;
}

export function setFieldText(target: Record<string, unknown>, path: string, locale: string, text: string): void {
    const keys = path.split('.');
    const last = keys.pop() as string;
    let parent = target;

    for (const key of keys) {
        if (!isObject(parent[key])) {
            parent[key] = {};
        }
        parent = parent[key] as Record<string, unknown>;
    }

    const current = parent[last];
    parent[last] = { ...(isObject(current) ? current : {}), [locale]: text };
}

export function plainTitle(html: string): string {
    const text = (new DOMParser().parseFromString(html, 'text/html').body.textContent ?? '')
        .replace(/\s+/g, ' ')
        .trim();
    const chars = Array.from(text);

    return chars.length > 50 ? `${chars.slice(0, 50).join('')}...` : text;
}

export function newItem(blockType: BlockTypeOption): BlockItem {
    const item = JSON.parse(JSON.stringify(blockType.default_item ?? {})) as BlockItem;

    return { ...item, id: crypto.randomUUID() };
}
