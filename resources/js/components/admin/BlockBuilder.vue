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
    ModalClose,
    Spacer,
    Tab,
    TabGroup,
    TabPanel,
    Tabs,
    Text,
} from '@/components/ui';
import {
    blockIcon,
    blockTitle,
    duplicatedContent,
    newBlockId,
    type BlockContent,
    type BlockTypeOption,
    type EditorBlock,
} from '@/lib/blocks';

const props = defineProps<{
    blockTypes: BlockTypeOption[];
    locale: string;
    multiLocale: boolean;
    options: BlockOptions;
    errors: Partial<Record<string, string>>;
    excludeType: string;
    excludeId: number;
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
const removing = ref<EditorBlock | null>(null);
const sourcePicker = ref<InstanceType<typeof BlockSourcePicker> | null>(null);
const searchInput = ref<HTMLElement | null>(null);

const types = computed(() => new Map(props.blockTypes.map((type) => [type.value, type])));

const matchingTypes = computed(() => {
    const needle = search.value.trim().toLowerCase();

    return props.blockTypes.filter(
        (type) => needle === '' || `${type.label} ${type.description}`.toLowerCase().includes(needle),
    );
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

function insert(type: string, content: BlockContent): void {
    const block: EditorBlock = { id: newBlockId(), type, content };
    const position = Math.min(insertAt.value ?? blocks.value.length, blocks.value.length);
    const next = [...blocks.value];

    next.splice(position, 0, block);
    blocks.value = next;
    open.add(key(block));
    insertAt.value = null;
    pickerOpen.value = false;
}

function addBlock(type: BlockTypeOption): void {
    insert(type.value, duplicatedContent(type.default_content));
}

function duplicate(block: EditorBlock): void {
    const index = blocks.value.indexOf(block);
    const copy: EditorBlock = { id: newBlockId(), type: block.type, content: duplicatedContent(block.content) };
    const next = [...blocks.value];

    next.splice(index + 1, 0, copy);
    blocks.value = next;
}

function remove(): void {
    blocks.value = blocks.value.filter((block) => block !== removing.value);
    removing.value = null;
}

function error(index: number): string | undefined {
    return props.errors[`blocks.${index}.type`];
}
</script>

<template>
    <div class="grid gap-6">
        <VueDraggable
            v-model="blocks"
            handle="[data-block-handle]"
            :animation="150"
            ghost-class="opacity-40"
            class="flex flex-col gap-3"
        >
            <Card v-for="(block, index) in blocks" :key="key(block)" class="overflow-hidden p-0!">
                <div class="flex items-center justify-between gap-3 bg-zinc-100 px-3 py-2 dark:bg-white/10">
                    <div data-block-handle class="cursor-grab text-zinc-400" title="Drag to reorder">
                        <Icon name="bars-3" variant="mini" />
                    </div>

                    <button type="button" class="flex min-w-0 grow items-center gap-2 text-left" @click="toggle(block)">
                        <Heading class="truncate">{{ blockTitle(block, locale, label(block)) }}</Heading>
                    </button>

                    <div class="flex shrink-0 items-center gap-1">
                        <Button
                            type="button"
                            size="sm"
                            variant="subtle"
                            :icon="open.has(key(block)) ? 'chevron-up' : 'chevron-down'"
                            aria-label="Toggle"
                            @click="toggle(block)"
                        />
                        <Dropdown align="end">
                            <template #trigger>
                                <Button
                                    type="button"
                                    size="sm"
                                    variant="subtle"
                                    icon="ellipsis-horizontal"
                                    aria-label="Options"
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
                                <MenuItem icon="arrow-up" @select="openPicker(index)">Add above</MenuItem>
                                <MenuItem icon="arrow-down" @select="openPicker(index + 1)">Add below</MenuItem>
                                <MenuItem icon="document-duplicate" @select="duplicate(block)">Duplicate</MenuItem>
                                <MenuSeparator />
                                <MenuItem icon="trash" variant="danger" @select="removing = block">Delete</MenuItem>
                            </Menu>
                        </Dropdown>
                    </div>
                </div>

                <div v-if="open.has(key(block))" class="grid gap-6 p-4">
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

                    <Input
                        v-if="types.get(block.type)?.has_anchor"
                        :model-value="String(block.content.anchor ?? '')"
                        label="Anchor"
                        description="Link directly to this block with #your-anchor."
                        icon="hashtag"
                        placeholder="contact"
                        @update:model-value="(value) => (block.content.anchor = value ?? '')"
                    />
                </div>
                <FieldError v-if="error(index)" :message="error(index)" class="px-4 pb-3" />
            </Card>
        </VueDraggable>

        <div>
            <Button type="button" icon="plus" variant="filled" @click="openPicker()">Add block</Button>
        </div>

        <Modal v-model:open="pickerOpen" heading="Add a block" class="sm:w-[calc(100vw-2rem)] md:max-w-5xl">
            <TabGroup v-model="pickerTab">
                <Tabs>
                    <Tab name="new">New block</Tab>
                    <Tab name="copy">From another page</Tab>
                </Tabs>
                <TabPanel name="new" class="grid gap-4">
                    <div ref="searchInput">
                        <Input v-model="search" icon="magnifying-glass" clearable placeholder="Search blocks…" />
                    </div>
                    <div
                        class="grid min-h-100 grid-cols-1 content-start gap-3 overflow-y-auto overscroll-contain p-1 sm:grid-cols-3 md:h-[calc(100vh-24rem)]"
                    >
                        <button
                            v-for="type in matchingTypes"
                            :key="type.value"
                            type="button"
                            class="flex h-fit flex-col gap-2 rounded-lg border border-zinc-200 p-4 text-left transition hover:border-zinc-300 hover:bg-zinc-50 dark:border-white/10 dark:hover:border-white/20 dark:hover:bg-white/5"
                            @click="addBlock(type)"
                        >
                            <Icon :name="blockIcon(type.icon)" class="size-6 text-zinc-400" />
                            <Heading>{{ type.label }}</Heading>
                            <Text size="sm">{{ type.description }}</Text>
                        </button>
                        <Text
                            v-if="matchingTypes.length === 0"
                            class="col-span-full py-10 text-center text-zinc-500 dark:text-zinc-400"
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
                        />
                    </div>
                </TabPanel>
            </TabGroup>
        </Modal>

        <Modal
            :open="removing !== null"
            heading="Remove block"
            description="Are you sure you want to remove this block? This cannot be undone."
            class="min-w-[22rem]"
            @update:open="(value) => !value && (removing = null)"
        >
            <div class="flex gap-2">
                <Spacer />
                <ModalClose>
                    <Button type="button" variant="ghost">Cancel</Button>
                </ModalClose>
                <Button type="button" variant="danger" @click="remove">Remove</Button>
            </div>
        </Modal>
    </div>
</template>
