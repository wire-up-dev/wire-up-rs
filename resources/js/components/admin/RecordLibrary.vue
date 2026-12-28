<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import StatusBadge from '@/components/admin/StatusBadge.vue';
import { Button, Heading, Icon, Input, Modal, Spacer, Text } from '@/components/ui';
import { getJson } from '@/lib/http';
import {
    closeRecordLibrary,
    libraryUrl,
    recordLibrary,
    type RecordLibraryPage,
    type RecordSummary,
} from '@/lib/records';

const records = ref<RecordSummary[]>([]);
const name = ref('');
const search = ref('');
const hasMore = ref(false);
const loading = ref(false);
const loaded = ref(false);
const selected = ref<string[]>([]);
const sentinel = ref<HTMLElement | null>(null);
let requestId = 0;
let searchTimer: ReturnType<typeof setTimeout> | undefined;

const open = computed({
    get: () => recordLibrary.open,
    set: (value: boolean) => {
        if (!value) {
            closeRecordLibrary(null);
        }
    },
});

const heading = computed(() => (name.value ? `Select ${name.value}` : 'Select records'));

async function load(more = false): Promise<void> {
    const recordTypeId = recordLibrary.recordTypeId;

    if (recordTypeId === null) {
        return;
    }

    const current = ++requestId;
    const params: Record<string, string | number> = { offset: more ? records.value.length : 0 };

    if (search.value.trim() !== '') {
        params.search = search.value.trim();
    }
    if (recordLibrary.exclude) {
        params.exclude = recordLibrary.exclude;
    }

    loading.value = true;

    try {
        const page = await getJson<RecordLibraryPage>(libraryUrl(recordTypeId, params));

        if (current !== requestId) {
            return;
        }

        name.value = page.name;
        records.value = more ? [...records.value, ...page.items] : page.items;
        hasMore.value = page.has_more;
        loaded.value = true;
    } finally {
        if (current === requestId) {
            loading.value = false;
        }
    }
}

function isChosen(id: string): boolean {
    return selected.value.includes(id);
}

function toggle(id: string): void {
    if (isChosen(id)) {
        selected.value = selected.value.filter((chosen) => chosen !== id);

        return;
    }

    if (recordLibrary.max === 1) {
        selected.value = [id];

        return;
    }

    if (selected.value.length < recordLibrary.max) {
        selected.value = [...selected.value, id];
    }
}

function insert(): void {
    closeRecordLibrary([...selected.value]);
}

watch(
    () => recordLibrary.open,
    (isOpen) => {
        if (!isOpen) {
            return;
        }

        selected.value = [...recordLibrary.selected];
        search.value = '';
        records.value = [];
        name.value = '';
        loaded.value = false;
        hasMore.value = false;
        void load();
    },
);

watch(search, () => {
    if (!recordLibrary.open) {
        return;
    }

    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => void load(), 400);
});

let observer: IntersectionObserver | null = null;

watch(sentinel, (element, previous) => {
    if (previous) {
        observer?.unobserve(previous);
    }
    if (element) {
        observer?.observe(element);
    }
});

onMounted(() => {
    observer = new IntersectionObserver(
        (entries) => {
            if (entries.some((entry) => entry.isIntersecting) && hasMore.value && !loading.value) {
                void load(true);
            }
        },
        { rootMargin: '100px' },
    );
    void nextTick(() => {
        if (sentinel.value) {
            observer?.observe(sentinel.value);
        }
    });
});

onBeforeUnmount(() => {
    observer?.disconnect();
    clearTimeout(searchTimer);
});
</script>

<template>
    <Modal
        :label="heading"
        v-model:open="open"
        :closable="false"
        class="w-[calc(100vw-2rem)] max-w-3xl sm:w-[calc(100vw-4rem)]"
    >
        <div class="flex flex-col gap-6">
            <div class="flex flex-col gap-4 md:flex-row md:items-center md:justify-between">
                <Heading size="lg">{{ heading }}</Heading>
                <Input
                    v-model="search"
                    aria-label="Search"
                    icon="magnifying-glass"
                    size="sm"
                    placeholder="Search..."
                    clearable
                    class="md:max-w-64"
                />
            </div>

            <div
                :class="[
                    '-mx-2 grid max-h-[60vh] min-h-120 content-start gap-1 overflow-y-auto overscroll-contain px-2 transition-opacity',
                    loading ? 'opacity-60' : '',
                ]"
            >
                <button
                    v-for="record in records"
                    :key="record.id"
                    type="button"
                    :class="[
                        'flex w-full items-center gap-3 rounded-lg border px-3 py-2.5 text-left transition',
                        isChosen(record.id)
                            ? 'border-sky-500 bg-sky-50 dark:border-sky-500/60 dark:bg-sky-500/10'
                            : 'border-zinc-200 hover:bg-zinc-50 dark:border-white/10 dark:hover:bg-white/5',
                    ]"
                    @click="toggle(record.id)"
                >
                    <span
                        :class="[
                            'flex size-5 shrink-0 items-center justify-center rounded-md border transition',
                            isChosen(record.id)
                                ? 'border-sky-500 bg-sky-500 text-white'
                                : 'border-zinc-300 dark:border-white/25',
                        ]"
                    >
                        <Icon v-if="isChosen(record.id)" name="check" variant="micro" class="size-3.5" />
                    </span>

                    <span
                        class="size-11 shrink-0 overflow-hidden rounded-md border border-zinc-200 bg-zinc-100 dark:border-white/10 dark:bg-white/5"
                    >
                        <img
                            v-if="record.thumbnail"
                            :src="record.thumbnail"
                            alt=""
                            class="size-full object-cover"
                            loading="lazy"
                        />
                        <span
                            v-else
                            class="flex size-full items-center justify-center text-zinc-300 dark:text-zinc-600"
                        >
                            <Icon name="photo" class="size-5" />
                        </span>
                    </span>

                    <span class="min-w-0 flex-1">
                        <Heading class="truncate">{{ record.title }}</Heading>
                        <Text v-if="record.details" size="sm" variant="subtle" class="truncate">{{
                            record.details
                        }}</Text>
                    </span>

                    <StatusBadge :color="record.status.color" class="shrink-0">{{ record.status.label }}</StatusBadge>
                </button>

                <div v-if="loaded && records.length === 0" class="py-12 text-center">
                    <Text variant="subtle">No {{ name || 'records' }} found.</Text>
                </div>

                <div v-if="hasMore" ref="sentinel" class="h-1" />
            </div>

            <div class="flex items-center gap-2">
                <Text variant="subtle">{{ selected.length }} / {{ recordLibrary.max }}</Text>
                <Spacer />
                <Button variant="ghost" @click="closeRecordLibrary(null)">Cancel</Button>
                <Button variant="primary" @click="insert">Select</Button>
            </div>
        </div>
    </Modal>
</template>
