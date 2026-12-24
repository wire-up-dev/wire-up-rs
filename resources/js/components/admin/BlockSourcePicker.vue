<script setup lang="ts">
import { onMounted, ref, watch } from 'vue';
import { Button, Heading, Icon, Input, Text } from '@/components/ui';
import { blockIcon, type CopiedBlock, type LinkedOriginal } from '@/lib/blocks';

interface SourceItem {
    type: string;
    id: number;
    title: string;
    blocks: number;
}

interface SourceBlock {
    id: number;
    label: string;
    icon: string;
    summary: string;
}

const props = defineProps<{
    excludeType: string;
    excludeId: number;
}>();

const emit = defineEmits<{
    copy: [block: CopiedBlock];
    link: [id: number, original: LinkedOriginal];
}>();

const search = ref('');
const groups = ref<{ heading: string; items: SourceItem[] }[]>([]);
const source = ref<{ title: string; public: boolean; blocks: SourceBlock[] } | null>(null);
const loading = ref(false);

let timer: ReturnType<typeof setTimeout> | undefined;

async function json<T>(url: string): Promise<T> {
    const response = await fetch(url, { headers: { Accept: 'application/json' } });

    return (await response.json()) as T;
}

async function load(): Promise<void> {
    loading.value = true;
    const query = new URLSearchParams({
        q: search.value,
        exclude_type: props.excludeType,
        exclude_id: String(props.excludeId),
    });

    groups.value = (await json<{ groups: typeof groups.value }>(`/admin/block-sources?${query}`)).groups;
    loading.value = false;
}

async function open(item: SourceItem): Promise<void> {
    source.value = await json(`/admin/block-sources/${item.type}/${item.id}`);
}

async function copy(block: SourceBlock): Promise<void> {
    emit('copy', await json(`/admin/blocks/${block.id}`));
}

async function link(block: SourceBlock): Promise<void> {
    emit('link', block.id, (await json<CopiedBlock>(`/admin/blocks/${block.id}`)).original);
}

function back(): void {
    source.value = null;
}

watch(search, () => {
    clearTimeout(timer);
    timer = setTimeout(load, 300);
});

onMounted(load);

defineExpose({ back });
</script>

<template>
    <div class="grid grid-cols-1 gap-4">
        <template v-if="source">
            <div class="flex items-center gap-3">
                <Button type="button" size="sm" variant="ghost" icon="arrow-left" aria-label="Back" @click="back" />
                <Heading>{{ source.title }}</Heading>
            </div>
            <Text v-if="!source.public"
                >Visitors can’t open this page, but a block you link will still show where you add it.</Text
            >
            <div class="grid grid-cols-1 gap-2">
                <div
                    v-for="block in source.blocks"
                    :key="block.id"
                    class="flex flex-wrap items-center gap-4 rounded-lg border border-zinc-200 p-3 dark:border-white/10"
                >
                    <Icon :name="blockIcon(block.icon)" class="size-5 shrink-0 text-zinc-400" />
                    <div class="min-w-0 flex-1 basis-40">
                        <Heading>{{ block.label }}</Heading>
                        <Text v-if="block.summary" size="sm" class="truncate">{{ block.summary }}</Text>
                    </div>
                    <div class="flex gap-2">
                        <Button type="button" size="sm" icon="document-duplicate" @click="copy(block)"
                            >Copy here</Button
                        >
                        <Button type="button" size="sm" icon="link" @click="link(block)">Link here</Button>
                    </div>
                </div>
                <Text v-if="source.blocks.length === 0">This page has no blocks.</Text>
            </div>
        </template>
        <template v-else>
            <Input
                v-model="search"
                aria-label="Search pages and records"
                icon="magnifying-glass"
                clearable
                placeholder="Search pages and records…"
            />
            <div class="grid grid-cols-1 gap-6">
                <div v-for="group in groups" :key="group.heading" class="grid grid-cols-1 gap-2">
                    <Heading class="text-zinc-500 dark:text-zinc-400">{{ group.heading }}</Heading>
                    <button
                        v-for="item in group.items"
                        :key="`${item.type}-${item.id}`"
                        type="button"
                        class="flex w-full items-center justify-between gap-4 rounded-lg border border-zinc-200 p-3 text-left transition hover:border-zinc-300 hover:bg-zinc-50 dark:border-white/10 dark:hover:border-white/20 dark:hover:bg-white/5"
                        @click="open(item)"
                    >
                        <Heading class="truncate">{{ item.title }}</Heading>
                        <Text size="sm" class="shrink-0">{{
                            item.blocks === 1 ? '1 block' : `${item.blocks} blocks`
                        }}</Text>
                    </button>
                </div>
                <Text v-if="!loading && groups.length === 0" class="py-10 text-center text-zinc-500 dark:text-zinc-400"
                    >No pages or records match your search.</Text
                >
            </div>
        </template>
    </div>
</template>
