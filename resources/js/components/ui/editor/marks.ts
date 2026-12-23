import { Mark, mergeAttributes } from '@tiptap/core';

declare module '@tiptap/core' {
    interface Commands<ReturnType> {
        badge: {
            setBadge: (attrs?: { bg?: string | null; color?: string | null }) => ReturnType;
            unsetBadge: () => ReturnType;
        };
        textColor: {
            setTextColor: (attrs?: { token?: string | null; color?: string | null }) => ReturnType;
            unsetTextColor: () => ReturnType;
        };
    }
}

const inlineElement = (name: string, tag: string, code = false) =>
    Mark.create({
        name,
        code,
        excludes: '',
        parseHTML: () => [{ tag }],
        renderHTML: ({ HTMLAttributes }) => [tag, HTMLAttributes, 0],
    });

export const inlineElements = [
    inlineElement('code', 'code', true),
    inlineElement('highlight', 'mark'),
    inlineElement('subscript', 'sub'),
    inlineElement('superscript', 'sup'),
];

export const Badge = Mark.create({
    name: 'badge',
    inclusive: false,

    addAttributes() {
        return {
            bg: {
                default: null,
                parseHTML: (element: HTMLElement) => element.getAttribute('data-badge-bg'),
                renderHTML: (attrs: { bg?: string | null }) =>
                    attrs.bg ? { 'data-badge-bg': attrs.bg, style: `background-color:${attrs.bg}` } : {},
            },
            color: {
                default: null,
                parseHTML: (element: HTMLElement) => element.getAttribute('data-badge-color'),
                renderHTML: (attrs: { color?: string | null }) =>
                    attrs.color ? { 'data-badge-color': attrs.color, style: `color:${attrs.color}` } : {},
            },
        };
    },

    parseHTML() {
        return [{ tag: 'span[data-badge]' }];
    },

    renderHTML({ HTMLAttributes }) {
        return ['span', mergeAttributes(HTMLAttributes, { 'data-badge': '', class: 'wire-badge' }), 0];
    },

    addCommands() {
        return {
            setBadge:
                (attrs = {}) =>
                ({ commands }) =>
                    commands.setMark(this.name, attrs),
            unsetBadge:
                () =>
                ({ commands }) =>
                    commands.unsetMark(this.name),
        };
    },
});

export const colorTokens: Record<string, { label: string; variable: string }> = {
    accent: { label: 'Accent', variable: '--wire-accent' },
    muted: { label: 'Muted', variable: '--wire-muted' },
    text: { label: 'Default', variable: '--wire-body-text' },
};

export const TextColor = Mark.create({
    name: 'textColor',
    inclusive: false,

    addAttributes() {
        return {
            token: {
                default: null,
                parseHTML: (element: HTMLElement) => element.getAttribute('data-color-token'),
                renderHTML: (attrs: { token?: string | null }) =>
                    attrs.token ? { 'data-color-token': attrs.token } : {},
            },
            color: {
                default: null,
                parseHTML: (element: HTMLElement) => element.getAttribute('data-color'),
                renderHTML: (attrs: { color?: string | null }) => (attrs.color ? { 'data-color': attrs.color } : {}),
            },
        };
    },

    parseHTML() {
        return [{ tag: 'span[data-color-token]' }, { tag: 'span[data-color]' }];
    },

    renderHTML({ HTMLAttributes }) {
        const token = HTMLAttributes['data-color-token'] as string | undefined;
        const value =
            token && colorTokens[token]
                ? `var(${colorTokens[token].variable})`
                : (HTMLAttributes['data-color'] as string | undefined);

        return ['span', mergeAttributes(HTMLAttributes, value ? { style: `color:${value}` } : {}), 0];
    },

    addCommands() {
        return {
            setTextColor:
                (attrs = {}) =>
                ({ commands }) =>
                    commands.setMark(this.name, {
                        token: attrs.token ?? null,
                        color: attrs.token ? null : (attrs.color ?? null),
                    }),
            unsetTextColor:
                () =>
                ({ commands }) =>
                    commands.unsetMark(this.name),
        };
    },
});
