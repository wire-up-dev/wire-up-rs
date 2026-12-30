import { translatedText } from '@/components/admin/blocks/fields';
import type { EditorBlock } from '@/lib/blocks';
import { plainText } from '@/lib/languages';

type Content = Record<string, unknown>;

interface FoundText {
    texts: unknown;
    inside: string[];
}

export interface TextGroup {
    key: string;
    texts: FoundText[];
    open?: () => void;
}

const shownWhen: Record<string, string> = {
    autoReplyMessage: 'autoReply',
    autoReplySubject: 'autoReply',
    badge: 'featured',
    homeLabel: 'showHome',
    namePlaceholder: 'askName',
};

const chosenIn: Record<string, string> = { fields: 'fieldOrder', labels: 'sources' };

const languageCode = /^[a-z]{2,3}([-_][a-z0-9]{2,8})*$/i;

export function hasText(texts: unknown, locale: string): boolean {
    return plainText(translatedText(texts, locale)) !== '';
}

export function isMissing(texts: unknown, source: string, locale: string): boolean {
    return locale !== source && hasText(texts, source) && !hasText(texts, locale);
}

function isTexts(node: Content, source: string): boolean {
    return (
        source in node &&
        Object.entries(node).every(
            ([code, text]) => languageCode.test(code) && (text === null || typeof text !== 'object'),
        )
    );
}

function textsIn(node: unknown, source: string, inside: string[] = []): FoundText[] {
    if (Array.isArray(node)) {
        return node.flatMap((item, index) => {
            const id = (item as Content | null)?.id;

            return textsIn(item, source, [...inside, typeof id === 'string' ? id : String(index)]);
        });
    }
    if (node === null || typeof node !== 'object') {
        return [];
    }

    const content = node as Content;

    if (isTexts(content, source)) {
        return [{ texts: content, inside }];
    }
    if (content.enabled === false) {
        return [];
    }

    return Object.entries(content).flatMap(([key, value]) => {
        const condition = shownWhen[key];

        if (condition && !content[condition]) {
            return [];
        }

        const chosen = content[chosenIn[key] ?? ''];

        if (Array.isArray(chosen) && value !== null && typeof value === 'object' && !Array.isArray(value)) {
            return Object.entries(value).flatMap(([name, entry]) =>
                chosen.map(String).includes(name) ? textsIn(entry, source, [...inside, name]) : [],
            );
        }

        return textsIn(value, source, inside);
    });
}

export const plainGroup = (key: string, texts: unknown[], open?: () => void): TextGroup => ({
    key,
    texts: texts.map((entry) => ({ texts: entry, inside: [] })),
    open,
});

export const blockGroups = (blocks: EditorBlock[], source: string, open: (block: EditorBlock) => void): TextGroup[] =>
    blocks.map((block) => ({
        key: `block-${String(block.id)}`,
        texts: textsIn(block.content, source),
        open: () => open(block),
    }));
