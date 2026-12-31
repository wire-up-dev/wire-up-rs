<script setup lang="ts">
import TextAlign from '@tiptap/extension-text-align';
import { Placeholder } from '@tiptap/extensions';
import StarterKit from '@tiptap/starter-kit';
import { EditorContent, useEditor } from '@tiptap/vue-3';
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import { cn } from '@/lib/cn';
import { useField } from '@/lib/field';
import Button from './Button.vue';
import Description from './Description.vue';
import Dropdown from './Dropdown.vue';
import { Badge, TextColor, colorTokens, inlineElements } from './editor/marks';
import { cleanPastedHtml } from './editor/paste';
import { defaultToolbar, parseToolbar } from './editor/toolbar';
import EditorButton from './EditorButton.vue';
import EditorPopover from './EditorPopover.vue';
import Field from './Field.vue';
import FieldError from './FieldError.vue';
import Icon from './Icon.vue';
import type { IconName } from './icons';
import Label from './Label.vue';
import Menu from './Menu.vue';
import MenuItem from './MenuItem.vue';
import { withScheme } from '@/lib/url';

const props = withDefaults(
    defineProps<{
        label?: string;
        description?: string;
        badge?: string;
        error?: string;
        placeholder?: string;
        toolbar?: string;
        disabled?: boolean;
        required?: boolean;
        minHeight?: string;
        class?: string;
    }>(),
    { toolbar: defaultToolbar, minHeight: 'min-h-32' },
);

const model = defineModel<string>({ default: '' });

const { id, labelId, errorId, invalid, describedBy } = useField(() => props.error);

const items = computed(() => parseToolbar(props.toolbar));

const editor = useEditor({
    content: model.value,
    editable: !props.disabled,
    extensions: [
        StarterKit.configure({
            heading: { levels: [1, 2, 3] },
            link: { openOnClick: false, HTMLAttributes: { target: null, rel: null } },
            code: false,
            trailingNode: false,
        }),
        TextAlign.configure({ types: ['heading', 'paragraph'] }),
        Placeholder.configure({ placeholder: props.placeholder ?? '' }),
        Badge,
        TextColor,
        ...inlineElements,
    ],
    editorProps: {
        attributes: () => ({
            class: 'wire-editor-content focus:outline-hidden',
            role: 'textbox',
            'aria-multiline': 'true',
            'aria-labelledby': labelId,
            ...(invalid.value ? { 'aria-invalid': 'true', 'aria-describedby': errorId } : {}),
        }),
        transformPastedHTML: cleanPastedHtml,
    },
    onUpdate: ({ editor: instance }) => {
        model.value = instance.isEmpty ? '' : instance.getHTML();
    },
});

watch(model, (value) => {
    const instance = editor.value;

    if (instance && value !== (instance.isEmpty ? '' : instance.getHTML())) {
        instance.commands.setContent(value, { emitUpdate: false });
    }
});

watch(
    () => props.disabled,
    (disabled) => editor.value?.setEditable(!disabled),
);

onBeforeUnmount(() => editor.value?.destroy());

const source = ref(false);
const sourceHtml = ref('');

function toggleSource() {
    source.value = !source.value;

    if (source.value) {
        sourceHtml.value = editor.value?.getHTML() ?? '';
    } else {
        editor.value?.commands.setContent(sourceHtml.value, { emitUpdate: true });
    }
}

function syncSource() {
    editor.value?.commands.setContent(sourceHtml.value, { emitUpdate: true });
}

const headings: { level: 0 | 1 | 2 | 3; label: string; icon: IconName }[] = [
    { level: 0, label: 'Paragraph', icon: 'bars-3-bottom-left' },
    { level: 1, label: 'Heading 1', icon: 'h1' },
    { level: 2, label: 'Heading 2', icon: 'h2' },
    { level: 3, label: 'Heading 3', icon: 'h3' },
];

const headingLabel = computed(() => {
    const active = headings.find(
        (heading) => heading.level > 0 && editor.value?.isActive('heading', { level: heading.level }),
    );

    return active ?? headings[0];
});

function setHeading(level: 0 | 1 | 2 | 3) {
    const chain = editor.value?.chain().focus();

    if (level === 0) {
        chain?.setParagraph().run();
    } else {
        chain?.toggleHeading({ level }).run();
    }
}

const alignments: { value: 'left' | 'center' | 'right' | 'justify'; label: string; icon: IconName }[] = [
    { value: 'left', label: 'Align left', icon: 'bars-3-bottom-left' },
    { value: 'center', label: 'Align center', icon: 'bars-3' },
    { value: 'right', label: 'Align right', icon: 'bars-3-bottom-right' },
    { value: 'justify', label: 'Justify', icon: 'bars-3-center-left' },
];

const alignmentIcon = computed<IconName>(
    () => alignments.find((item) => editor.value?.isActive({ textAlign: item.value }))?.icon ?? 'bars-3-bottom-left',
);

const linkUrl = ref('');

function loadLink() {
    linkUrl.value = (editor.value?.getAttributes('link').href as string | undefined) ?? '';
}

function applyLink(close: () => void) {
    const newLink = editor.value?.isActive('link') ? {} : { target: '_blank', rel: 'noopener noreferrer nofollow' };
    const chain = editor.value?.chain().focus().extendMarkRange('link');

    if (linkUrl.value.trim() === '') {
        chain?.unsetLink().run();
    } else {
        chain?.setLink({ href: linkUrl.value.trim(), ...newLink }).run();
    }

    close();
}

const badgeBg = ref('#2563eb');
const badgeColor = ref('#ffffff');

function loadBadge() {
    const attrs = editor.value?.getAttributes('badge') ?? {};
    badgeBg.value = (attrs.bg as string | undefined) ?? badgeBg.value;
    badgeColor.value = (attrs.color as string | undefined) ?? badgeColor.value;
}

const customColor = ref('#2563eb');

function loadColor() {
    const attrs = editor.value?.getAttributes('textColor') ?? {};
    customColor.value = (attrs.color as string | undefined) ?? customColor.value;
}

const popoverCard = 'grid gap-3';
</script>

<template>
    <Field :class="props.class">
        <Label v-if="label" :id="`${id}-label`" :for="id" :badge="badge">{{ label }}</Label>
        <Description v-if="description">{{ description }}</Description>
        <div
            :class="
                cn(
                    'rounded-lg border border-zinc-200 border-b-zinc-300/80 bg-white shadow-xs dark:border-white/10 dark:bg-white/10',
                    'has-focus-visible:outline-default',
                    invalid && 'border-red-500 dark:border-red-500',
                    disabled && 'opacity-75',
                )
            "
        >
            <div
                v-if="editor"
                class="flex flex-wrap items-center gap-0.5 border-b border-zinc-200 p-1 dark:border-white/10"
                role="toolbar"
            >
                <template v-for="(item, index) in items" :key="index">
                    <div v-if="item === 'separator'" class="mx-1 h-5 w-px bg-zinc-200 dark:bg-white/10" />
                    <div v-else-if="item === 'spacer'" class="flex-1" />

                    <Dropdown v-else-if="item === 'heading'">
                        <template #trigger>
                            <button
                                type="button"
                                class="inline-flex h-8 items-center gap-1 rounded-md px-2 text-sm text-zinc-600 hover:bg-zinc-800/5 dark:text-zinc-300 dark:hover:bg-white/10"
                                aria-label="Text style"
                                @mousedown.prevent
                            >
                                <Icon :name="headingLabel.icon" variant="mini" />
                                <Icon name="chevron-down" variant="micro" class="text-zinc-400" />
                            </button>
                        </template>
                        <Menu class="min-w-40">
                            <MenuItem
                                v-for="heading in headings"
                                :key="heading.level"
                                :icon="heading.icon"
                                @select="setHeading(heading.level)"
                                >{{ heading.label }}</MenuItem
                            >
                        </Menu>
                    </Dropdown>

                    <EditorButton
                        v-else-if="item === 'bold'"
                        icon="bold"
                        label="Bold"
                        :active="editor.isActive('bold')"
                        @click="editor.chain().focus().toggleBold().run()"
                    />
                    <EditorButton
                        v-else-if="item === 'italic'"
                        icon="italic"
                        label="Italic"
                        :active="editor.isActive('italic')"
                        @click="editor.chain().focus().toggleItalic().run()"
                    />
                    <EditorButton
                        v-else-if="item === 'underline'"
                        icon="underline"
                        label="Underline"
                        :active="editor.isActive('underline')"
                        @click="editor.chain().focus().toggleUnderline().run()"
                    />
                    <EditorButton
                        v-else-if="item === 'strike'"
                        icon="strikethrough"
                        label="Strikethrough"
                        :active="editor.isActive('strike')"
                        @click="editor.chain().focus().toggleStrike().run()"
                    />
                    <EditorButton
                        v-else-if="item === 'bullet'"
                        icon="list-bullet"
                        label="Bullet list"
                        :active="editor.isActive('bulletList')"
                        @click="editor.chain().focus().toggleBulletList().run()"
                    />
                    <EditorButton
                        v-else-if="item === 'ordered'"
                        icon="numbered-list"
                        label="Numbered list"
                        :active="editor.isActive('orderedList')"
                        @click="editor.chain().focus().toggleOrderedList().run()"
                    />
                    <EditorButton
                        v-else-if="item === 'undo'"
                        icon="arrow-uturn-left"
                        label="Undo"
                        :disabled="!editor.can().undo()"
                        @click="editor.chain().focus().undo().run()"
                    />
                    <EditorButton
                        v-else-if="item === 'redo'"
                        icon="arrow-uturn-right"
                        label="Redo"
                        :disabled="!editor.can().redo()"
                        @click="editor.chain().focus().redo().run()"
                    />
                    <EditorButton
                        v-else-if="item === 'source'"
                        icon="code-bracket"
                        label="View source"
                        :active="source"
                        @click="toggleSource"
                    />

                    <Dropdown v-else-if="item === 'align'">
                        <template #trigger>
                            <EditorButton :icon="alignmentIcon" label="Alignment" />
                        </template>
                        <Menu class="min-w-40">
                            <MenuItem
                                v-for="alignment in alignments"
                                :key="alignment.value"
                                :icon="alignment.icon"
                                @select="editor.chain().focus().setTextAlign(alignment.value).run()"
                                >{{ alignment.label }}</MenuItem
                            >
                        </Menu>
                    </Dropdown>

                    <EditorPopover
                        v-else-if="item === 'link'"
                        v-slot="{ close }"
                        icon="link"
                        label="Link"
                        :active="editor.isActive('link')"
                        @open="loadLink"
                    >
                        <form :class="popoverCard" @submit.prevent="applyLink(close)">
                            <input
                                v-model="linkUrl"
                                type="url"
                                aria-label="Address"
                                @change="linkUrl = ($event.target as HTMLInputElement).value = withScheme(linkUrl)"
                                :placeholder="'https://'"
                                class="h-8 w-full rounded-md border border-zinc-200 bg-white px-2 text-base sm:text-sm text-zinc-800 placeholder:text-zinc-500 dark:placeholder:text-white/68 dark:border-white/10 dark:bg-white/10 dark:text-white"
                            />
                            <div class="flex items-center justify-between gap-2">
                                <button
                                    type="button"
                                    class="text-sm text-zinc-500 hover:text-zinc-800 dark:text-zinc-300 dark:hover:text-white"
                                    @click="
                                        linkUrl = '';
                                        applyLink(close);
                                    "
                                >
                                    Remove
                                </button>
                                <Button type="submit" size="sm" variant="primary">Apply</Button>
                            </div>
                        </form>
                    </EditorPopover>

                    <EditorPopover
                        v-else-if="item === 'textcolor'"
                        v-slot="{ close }"
                        icon="paint-brush"
                        label="Text color"
                        :active="editor.isActive('textColor')"
                        class="w-56"
                        @open="loadColor"
                    >
                        <div :class="popoverCard">
                            <span class="text-xs font-medium text-zinc-500 dark:text-zinc-300">Theme colors</span>
                            <button
                                v-for="(token, key) in colorTokens"
                                :key="key"
                                type="button"
                                class="flex items-center gap-3 rounded-md px-2 py-1.5 text-left text-sm text-zinc-700 hover:bg-zinc-100 dark:text-zinc-200 dark:hover:bg-zinc-600"
                                @click="
                                    editor.chain().focus().setTextColor({ token: key }).run();
                                    close();
                                "
                            >
                                <span
                                    class="size-4 shrink-0 rounded-full ring-1 ring-black/20 dark:ring-white/25"
                                    :style="{ backgroundColor: `var(${token.variable})` }"
                                />
                                {{ token.label }}
                            </button>
                            <div class="border-t border-zinc-200 dark:border-white/10" />
                            <div class="flex items-center justify-between gap-3">
                                <span class="text-sm text-zinc-700 dark:text-zinc-200">Custom</span>
                                <div class="flex items-center gap-2">
                                    <input
                                        v-model="customColor"
                                        type="color"
                                        aria-label="Custom color"
                                        class="h-7 w-10 cursor-pointer rounded border border-zinc-200 bg-transparent dark:border-white/10"
                                    />
                                    <Button
                                        size="sm"
                                        @click="
                                            editor.chain().focus().setTextColor({ color: customColor }).run();
                                            close();
                                        "
                                        >Use</Button
                                    >
                                </div>
                            </div>
                            <button
                                type="button"
                                class="text-left text-sm text-zinc-500 hover:text-zinc-800 dark:text-zinc-300 dark:hover:text-white"
                                @click="
                                    editor.chain().focus().unsetTextColor().run();
                                    close();
                                "
                            >
                                Remove color
                            </button>
                        </div>
                    </EditorPopover>

                    <EditorPopover
                        v-else-if="item === 'badge'"
                        v-slot="{ close }"
                        icon="tag"
                        label="Badge"
                        :active="editor.isActive('badge')"
                        @open="loadBadge"
                    >
                        <div :class="popoverCard">
                            <span
                                class="wire-badge justify-self-start"
                                :style="{ backgroundColor: badgeBg, color: badgeColor }"
                                >Badge</span
                            >
                            <div class="flex items-center justify-between gap-3">
                                <span class="text-sm text-zinc-700 dark:text-zinc-200">Background</span>
                                <input
                                    v-model="badgeBg"
                                    type="color"
                                    aria-label="Background color"
                                    class="h-7 w-10 cursor-pointer rounded border border-zinc-200 bg-transparent dark:border-white/10"
                                />
                            </div>
                            <div class="flex items-center justify-between gap-3">
                                <span class="text-sm text-zinc-700 dark:text-zinc-200">Text</span>
                                <input
                                    v-model="badgeColor"
                                    type="color"
                                    aria-label="Text color"
                                    class="h-7 w-10 cursor-pointer rounded border border-zinc-200 bg-transparent dark:border-white/10"
                                />
                            </div>
                            <div class="flex items-center justify-between gap-2 pt-1">
                                <button
                                    type="button"
                                    class="text-sm text-zinc-500 hover:text-zinc-800 dark:text-zinc-300 dark:hover:text-white"
                                    @click="
                                        editor.chain().focus().unsetBadge().run();
                                        close();
                                    "
                                >
                                    Remove
                                </button>
                                <Button
                                    size="sm"
                                    variant="primary"
                                    @click="
                                        editor.chain().focus().setBadge({ bg: badgeBg, color: badgeColor }).run();
                                        close();
                                    "
                                    >Apply</Button
                                >
                            </div>
                        </div>
                    </EditorPopover>
                </template>
            </div>

            <EditorContent
                v-show="!source"
                :id="id"
                :editor="editor"
                :class="cn('px-3 py-2 text-base sm:text-sm text-zinc-800 dark:text-zinc-100', minHeight)"
                data-slot="content"
            />
            <textarea
                v-if="source"
                v-model="sourceHtml"
                spellcheck="false"
                rows="8"
                class="block w-full resize-y border-0 bg-transparent p-3 font-mono text-xs leading-relaxed text-zinc-700 focus:ring-0 focus:outline-hidden dark:text-white"
                @change="syncSource"
            />
        </div>
        <FieldError :id="errorId" :message="error" />
    </Field>
</template>
