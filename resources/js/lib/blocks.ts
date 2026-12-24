import type { IconName } from '@/components/ui/icons';

export type BlockContent = Record<string, unknown>;

export interface EditorBlock {
    id: number | string;
    type: string;
    content: BlockContent;
}

export interface LinkedOriginal {
    label: string;
    summary: string;
    page: string;
    edit_url: string | null;
    can_copy: boolean;
}

export interface LinkedBlocks {
    originals: Record<string, LinkedOriginal>;
    places: Record<string, string[]>;
}

export interface CopiedBlock {
    type: string;
    content: BlockContent;
    original: LinkedOriginal;
}

export interface BlockTypeOption {
    value: string;
    label: string;
    icon: string;
    description: string;
    has_anchor: boolean;
    max_items: number | null;
    default_content: BlockContent;
    default_item: BlockContent | null;
}

const iconFallbacks: Record<string, IconName> = {
    'gallery-thumbnails': 'window',
    'layout-list': 'queue-list',
    'list-collapse': 'chevron-up-down',
    images: 'rectangle-group',
    handshake: 'hand-raised',
    mail: 'envelope',
};

export function blockIcon(name: string): IconName {
    return iconFallbacks[name] ?? (name as IconName);
}

export function newBlockId(): string {
    return `new-${crypto.randomUUID()}`;
}

export function isNewBlock(block: EditorBlock): boolean {
    return typeof block.id === 'string';
}

function plainText(html: string): string {
    const spaced = html.replace(/<\/(p|div|li|h[1-6])\s*>|<br\s*\/?>/gi, ' ');

    return (new DOMParser().parseFromString(spaced, 'text/html').body.textContent ?? '').replace(/\s+/g, ' ').trim();
}

export function blockTitle(block: EditorBlock, locale: string, label: string): string {
    const headings = block.content.heading;
    const heading =
        headings && typeof headings === 'object' && !Array.isArray(headings)
            ? (headings as Record<string, unknown>)[locale]
            : undefined;
    const text = plainText(typeof heading === 'string' || typeof heading === 'number' ? String(heading) : '');
    const chars = Array.from(text);

    if (chars.length === 0) {
        return label;
    }

    return chars.length > 50 ? `${chars.slice(0, 50).join('').trimEnd()}...` : text;
}

function withFreshIds(value: unknown, replacements: Map<string, string>): unknown {
    if (Array.isArray(value)) {
        return value.map((entry) => withFreshIds(entry, replacements));
    }

    if (value !== null && typeof value === 'object') {
        const fresh: Record<string, unknown> = {};

        for (const [key, entry] of Object.entries(value)) {
            fresh[key] = withFreshIds(entry, replacements);
        }

        if (typeof fresh.id === 'string') {
            const id = crypto.randomUUID();
            replacements.set(fresh.id, id);
            fresh.id = id;
        }

        return fresh;
    }

    return value;
}

function remapped(value: unknown, replacements: Map<string, string>): unknown {
    if (Array.isArray(value)) {
        return value.map((entry) => remapped(entry, replacements));
    }

    if (value !== null && typeof value === 'object') {
        return Object.fromEntries(Object.entries(value).map(([key, entry]) => [key, remapped(entry, replacements)]));
    }

    return typeof value === 'string' ? (replacements.get(value) ?? value) : value;
}

export function duplicatedContent(content: BlockContent): BlockContent {
    const replacements = new Map<string, string>();

    const fresh = Object.fromEntries(
        Object.entries(content).map(([key, entry]) => [key, withFreshIds(entry, replacements)]),
    );

    return remapped(fresh, replacements) as BlockContent;
}

const GROUPS: [string, string[]][] = [
    ['Most used', ['hero', 'text-image', 'rich-text', 'feature-cards', 'gallery', 'contact-form']],
    ['Text and buttons', ['accordion', 'buttons', 'code', 'pricing', 'stats', 'team', 'testimonials']],
    ['Media', ['audio', 'downloads', 'photo', 'sponsors', 'video']],
    ['Your content', ['collection', 'record-nav', 'search', 'breadcrumb']],
    ['Forms and maps', ['booking', 'location', 'newsletter']],
    ['Spacing', ['divider', 'spacer']],
];

export function blockGroups(types: BlockTypeOption[]): { label: string; types: BlockTypeOption[] }[] {
    const byValue = new Map(types.map((type) => [type.value, type]));
    const grouped = new Set(['linked', ...GROUPS.flatMap(([, values]) => values)]);
    const other = types.filter((type) => !grouped.has(type.value));

    return [
        ...GROUPS.map(([label, values]) => ({
            label,
            types: values.flatMap((value) => byValue.get(value) ?? []),
        })),
        { label: 'Other', types: other },
    ].filter((group) => group.types.length > 0);
}
