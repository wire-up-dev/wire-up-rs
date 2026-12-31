<script setup lang="ts">
import { computed, nextTick, reactive, ref, watch } from 'vue';
import { VueDraggable } from 'vue-draggable-plus';
import { blockForms } from '@/components/admin/blocks';
import type { BlockOptions } from '@/components/admin/blocks/fields';
import BlockSourcePicker from '@/components/admin/BlockSourcePicker.vue';
import {
    Button,
    Card,
    Dropdown,
    FieldError,
    Heading,
    Icon,
    Input,
    Menu,
    MenuItem,
    MenuSeparator,
    Modal,
    Tab,
    TabGroup,
    TabPanel,
    Tabs,
    Text,
} from '@/components/ui';
import {
    blockGroups,
    blockIcon,
    blockTitle,
    duplicatedContent,
    newBlockId,
    type BlockContent,
    type BlockTypeOption,
    type CopiedBlock,
    type EditorBlock,
    type LinkedBlocks,
    type LinkedOriginal,
} from '@/lib/blocks';
import { announce } from '@/lib/announce';
import { cn } from '@/lib/cn';
import { fields } from '@/lib/field';
import { clearFailures, toast } from '@/lib/toast';
import { containsWords } from '@/lib/words';

const props = defineProps<{
    blockTypes: BlockTypeOption[];
    locale: string;
    multiLocale: boolean;
    options: BlockOptions;
    errors: Partial<Record<string, string>>;
    excludeType: string;
    excludeId: number;
    linkedBlocks: LinkedBlocks;
}>();

defineEmits<{ switchLocale: [] }>();

const blocks = defineModel<EditorBlock[]>({ required: true });

const open = reactive(
    new Set<string>(blocks.value.filter((block) => typeof block.id === 'string').map((block) => String(block.id))),
);
const pickerOpen = ref(false);
const pickerTab = ref('new');
const insertAt = ref<number | null>(null);
const search = ref('');
const sourcePicker = ref<InstanceType<typeof BlockSourcePicker> | null>(null);
const searchInput = ref<HTMLElement | null>(null);
const addArea = ref<HTMLElement | null>(null);

const types = computed(() => new Map(props.blockTypes.map((type) => [type.value, type])));

const justLinked = reactive<Record<string, LinkedOriginal>>({});

const typeGroups = computed(() => {
    const needle = search.value.trim();

    if (needle !== '') {
        const found = props.blockTypes.filter(
            (type) => type.value !== 'linked' && containsWords(`${type.label} ${type.description}`, needle),
        );

        const named = found.filter((type) => containsWords(type.label, needle));
        const sorted = [...named, ...found.filter((type) => !named.includes(type))];

        return sorted.length > 0 ? [{ label: null, types: sorted }] : [];
    }

    return blockGroups(props.blockTypes);
});

watch(
    () => blocks.value.map((block) => block.id),
    (ids, previous) => {
        if (previous.length !== ids.length) {
            return;
        }

        ids.forEach((id, index) => {
            const before = previous[index];

            if (typeof before === 'string' && typeof id === 'number' && open.has(before)) {
                open.delete(before);
                open.add(String(id));
            }
        });
    },
);

function key(block: EditorBlock): string {
    return String(block.id);
}

function label(block: EditorBlock): string {
    return types.value.get(block.type)?.label ?? block.type;
}

function original(block: EditorBlock): LinkedOriginal | undefined {
    const id = String(block.content.block);

    return props.linkedBlocks.originals[id] ?? justLinked[id];
}

function title(block: EditorBlock): string {
    if (block.type !== 'linked') {
        return blockTitle(block, props.locale, label(block));
    }

    const source = original(block);

    return source?.summary || source?.label || label(block);
}

function places(block: EditorBlock): string[] {
    return props.linkedBlocks.places[key(block)] ?? [];
}

function link(id: number, source: LinkedOriginal): void {
    justLinked[String(id)] = source;
    insert('linked', { block: id, anchor: '' });
}

async function unlink(block: EditorBlock): Promise<void> {
    clearFailures('linked-block');

    const response = await fetch(`/admin/blocks/${String(block.content.block)}`, {
        headers: { Accept: 'application/json' },
    });

    if (!response.ok) {
        toast({ text: 'The block couldn’t be copied. Try again.', variant: 'danger', about: 'linked-block' });

        return;
    }

    const copied = (await response.json()) as CopiedBlock;
    const anchor = block.content.anchor;

    block.type = copied.type;
    block.content = { ...duplicatedContent(copied.content), anchor };
}

function toggle(block: EditorBlock): void {
    if (open.has(key(block))) {
        open.delete(key(block));
    } else {
        open.add(key(block));
    }
}

function setAllOpen(value: boolean): void {
    open.clear();

    if (value) {
        blocks.value.forEach((block) => open.add(key(block)));
    }
}

function openPicker(position: number | null = null): void {
    insertAt.value = position;
    search.value = '';
    pickerTab.value = 'new';
    sourcePicker.value?.back();
    pickerOpen.value = true;
    void nextTick(() => searchInput.value?.querySelector('input')?.focus());
}

let added: string | null = null;

function insert(type: string, content: BlockContent): void {
    const block: EditorBlock = { id: newBlockId(), type, content };
    const position = Math.min(insertAt.value ?? blocks.value.length, blocks.value.length);
    const next = [...blocks.value];

    next.splice(position, 0, block);
    blocks.value = next;
    open.add(key(block));
    insertAt.value = null;
    added = key(block);
    pickerOpen.value = false;
}

function showAdded(event: Event): void {
    const card = added && document.getElementById(`block-${added}`);
    added = null;

    if (!card) {
        return;
    }

    event.preventDefault();
    const field = [...card.querySelectorAll<HTMLElement>(fields)].find(
        (element) => element.checkVisibility() && !element.closest('[data-block-anchor]'),
    );
    card.scrollIntoView({ block: 'start' });
    (field ?? card.querySelector<HTMLElement>('button[aria-expanded]'))?.focus({ preventScroll: true });
}

function addBlock(type: BlockTypeOption): void {
    insert(type.value, duplicatedContent(type.default_content));
}

const searching = ref(false);
const firstMatch = computed(() => (search.value.trim() === '' ? null : (typeGroups.value[0]?.types[0] ?? null)));

watch(firstMatch, (type) => {
    if (type) {
        announce(`Press Enter to add ${type.label}`);
    }
});

function addFirstMatch(event: KeyboardEvent): void {
    if (event.isComposing || event.repeat || !firstMatch.value) {
        return;
    }

    event.preventDefault();
    addBlock(firstMatch.value);
}

function duplicate(block: EditorBlock): void {
    const index = blocks.value.indexOf(block);
    const copy: EditorBlock = {
        id: newBlockId(),
        type: block.type,
        content: duplicatedContent(block.content),
    };
    const next = [...blocks.value];

    next.splice(index + 1, 0, copy);
    blocks.value = next;
}

function move(block: EditorBlock, by: -1 | 1): void {
    const index = blocks.value.indexOf(block);
    const next = [...blocks.value];

    next.splice(index, 1);
    next.splice(index + by, 0, block);
    blocks.value = next;
    announce(`${title(block)} moved to ${index + by + 1} of ${next.length}.`);
}

function focusBlock(block: EditorBlock | undefined): void {
    void nextTick(() => {
        const card = block ? document.getElementById(`block-${key(block)}`) : addArea.value;
        card?.querySelector<HTMLElement>(block ? 'button[aria-expanded]' : 'button')?.focus();
    });
}

function remove(block: EditorBlock): void {
    const index = blocks.value.indexOf(block);
    const left = blocks.value.filter((candidate) => candidate !== block);
    blocks.value = left;
    focusBlock(left[index] ?? left.at(-1));

    toast({
        text: `${title(block)} removed.`,
        duration: 6000,
        action: {
            label: 'Undo',
            run: () => {
                const next = [...blocks.value];
                next.splice(Math.min(index, next.length), 0, block);
                blocks.value = next;
                focusBlock(block);
            },
        },
    });
}

defineExpose({ reveal: (block: EditorBlock) => open.add(key(block)) });

function error(index: number): string | undefined {
    return props.errors[`blocks.${index}.type`];
}
</script>

<template>
    <div class="grid grid-cols-1 gap-6">
        <VueDraggable
            v-model="blocks"
            handle="[data-block-handle]"
            :animation="150"
            ghost-class="opacity-40"
            class="flex flex-col gap-3"
        >
            <Card
                v-for="(block, index) in blocks"
                :id="`block-${key(block)}`"
                :data-text-group="`block-${key(block)}`"
                :key="key(block)"
                class="scroll-mt-20 overflow-hidden p-0!"
            >
                <div class="flex items-center justify-between gap-3 bg-zinc-100 px-3 py-2 dark:bg-white/10">
                    <div
                        data-block-handle
                        class="relative touch-target cursor-grab text-zinc-400"
                        title="Drag to reorder"
                    >
                        <Icon name="bars-3" variant="mini" />
                    </div>

                    <h3 class="flex min-w-0 grow">
                        <button
                            type="button"
                            class="group relative flex min-w-0 grow touch-target-y items-center gap-2 rounded-md text-left"
                            :aria-expanded="open.has(key(block))"
                            @click="toggle(block)"
                        >
                            <Heading class="truncate">{{ title(block) }}</Heading>
                            <Text
                                v-if="title(block) !== label(block)"
                                as="span"
                                size="sm"
                                class="shrink-0 text-zinc-600"
                                >{{ label(block) }}</Text
                            >
                            <Icon
                                v-if="block.type === 'linked'"
                                name="link"
                                variant="micro"
                                class="shrink-0 text-zinc-400"
                            />
                            <Icon
                                :name="open.has(key(block)) ? 'chevron-up' : 'chevron-down'"
                                variant="mini"
                                class="ml-auto shrink-0 text-zinc-400 group-hover:text-zinc-800 dark:group-hover:text-white"
                            />
                        </button>
                    </h3>

                    <div class="flex shrink-0 items-center gap-1">
                        <Dropdown align="end">
                            <template #trigger>
                                <Button
                                    type="button"
                                    size="sm"
                                    variant="subtle"
                                    icon="ellipsis-horizontal"
                                    tooltip="Options"
                                    :aria-label="`Options for ${title(block)}`"
                                />
                            </template>
                            <Menu>
                                <MenuItem
                                    v-if="!open.has(key(block))"
                                    icon="arrows-pointing-out"
                                    @select="setAllOpen(true)"
                                    >Expand all</MenuItem
                                >
                                <MenuItem v-else icon="arrows-pointing-in" @select="setAllOpen(false)"
                                    >Collapse all</MenuItem
                                >
                                <MenuSeparator />
                                <MenuItem v-if="index > 0" icon="arrow-up" @select="move(block, -1)">Move up</MenuItem>
                                <MenuItem v-if="index < blocks.length - 1" icon="arrow-down" @select="move(block, 1)"
                                    >Move down</MenuItem
                                >
                                <MenuSeparator v-if="blocks.length > 1" />
                                <MenuItem icon="plus" @select="openPicker(index)">Add above</MenuItem>
                                <MenuItem icon="plus" @select="openPicker(index + 1)">Add below</MenuItem>
                                <MenuItem icon="document-duplicate" @select="duplicate(block)">Duplicate</MenuItem>
                                <MenuSeparator />
                                <MenuItem icon="trash" variant="danger" @select="remove(block)">Delete</MenuItem>
                            </Menu>
                        </Dropdown>
                    </div>
                </div>

                <div v-if="open.has(key(block))" class="grid gap-6 p-4">
                    <Text v-if="places(block).length" size="sm">Also shown on {{ places(block).join(', ') }}.</Text>

                    <template v-if="block.type === 'linked'">
                        <div v-if="original(block)" class="flex flex-wrap items-center justify-between gap-3">
                            <Text>{{ original(block)?.label }} from {{ original(block)?.page }}</Text>
                            <div class="flex items-center gap-2">
                                <Button
                                    v-if="original(block)?.edit_url"
                                    :href="original(block)?.edit_url ?? undefined"
                                    external
                                    target="_blank"
                                    size="sm"
                                    icon="pencil-square"
                                    >Edit original</Button
                                >
                                <Button
                                    v-if="original(block)?.can_copy"
                                    type="button"
                                    size="sm"
                                    variant="ghost"
                                    @click="unlink(block)"
                                    >Unlink</Button
                                >
                            </div>
                        </div>
                        <Text v-else>The original block was deleted. Remove this one.</Text>
                    </template>

                    <component
                        :is="blockForms[block.type]"
                        v-if="blockForms[block.type] && types.get(block.type)"
                        :content="block.content"
                        :locale="locale"
                        :multi-locale="multiLocale"
                        :options="options"
                        :block-type="types.get(block.type)"
                        @switch-locale="$emit('switchLocale')"
                    />

                    <div v-if="types.get(block.type)?.has_anchor" data-block-anchor>
                        <Input
                            :model-value="String(block.content.anchor ?? '')"
                            label="Anchor"
                            description="Link directly to this block with #your-anchor."
                            icon="hashtag"
                            placeholder="contact"
                            @update:model-value="(value) => (block.content.anchor = value ?? '')"
                        />
                    </div>
                </div>
                <FieldError v-if="error(index)" :message="error(index)" class="px-4 pb-3" />
            </Card>
        </VueDraggable>

        <div ref="addArea">
            <Button type="button" icon="plus" variant="filled" @click="openPicker()">Add block</Button>
        </div>

        <Modal
            v-model:open="pickerOpen"
            heading="Add a block"
            class="sm:w-[calc(100vw-2rem)] md:max-w-5xl"
            @close-auto-focus="showAdded"
        >
            <TabGroup v-model="pickerTab" class="grid-cols-1">
                <Tabs>
                    <Tab name="new">New block</Tab>
                    <Tab name="copy">From another page</Tab>
                </Tabs>
                <TabPanel name="new" class="grid gap-4">
                    <div ref="searchInput">
                        <Input
                            v-model="search"
                            aria-label="Search blocks"
                            icon="magnifying-glass"
                            clearable
                            placeholder="Search blocks…"
                            @focus="searching = true"
                            @blur="searching = false"
                            @keydown.enter="addFirstMatch"
                        />
                    </div>
                    <div
                        class="grid min-h-100 grid-cols-1 content-start gap-3 overflow-y-auto overscroll-contain p-1 sm:grid-cols-3 md:h-[calc(100vh-24rem)]"
                    >
                        <template v-for="group in typeGroups" :key="group.label ?? 'found'">
                            <Heading v-if="group.label" :level="3" class="col-span-full pt-2 first:pt-0">{{
                                group.label
                            }}</Heading>
                            <button
                                v-for="type in group.types"
                                :key="type.value"
                                type="button"
                                :class="
                                    cn(
                                        'flex h-fit flex-col gap-2 rounded-lg border border-zinc-200 p-4 text-left transition hover:border-zinc-300 hover:bg-zinc-50 dark:border-white/10 dark:hover:border-white/20 dark:hover:bg-white/5',
                                        searching &&
                                            type === firstMatch &&
                                            'border-zinc-800 bg-zinc-50 hover:border-zinc-800 dark:border-white/70 dark:bg-white/5 dark:hover:border-white/70',
                                    )
                                "
                                :data-first-match="(searching && type === firstMatch) || undefined"
                                @click="addBlock(type)"
                            >
                                <Icon :name="blockIcon(type.icon)" class="size-6 text-zinc-400" />
                                <Heading>{{ type.label }}</Heading>
                                <Text size="sm">{{ type.description }}</Text>
                            </button>
                        </template>
                        <Text
                            v-if="typeGroups.length === 0"
                            class="col-span-full py-10 text-center text-zinc-500 dark:text-zinc-300"
                            >No blocks match your search.</Text
                        >
                    </div>
                </TabPanel>
                <TabPanel name="copy">
                    <div class="min-h-100 overflow-y-auto overscroll-contain p-1 md:h-[calc(100vh-24rem)]">
                        <BlockSourcePicker
                            ref="sourcePicker"
                            :exclude-type="excludeType"
                            :exclude-id="excludeId"
                            @copy="(source) => insert(source.type, duplicatedContent(source.content))"
                            @link="link"
                        />
                    </div>
                </TabPanel>
            </TabGroup>
        </Modal>
    </div>
</template>
