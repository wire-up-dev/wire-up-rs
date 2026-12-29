<script setup lang="ts">
import { router, usePage } from '@inertiajs/vue3';
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue';
import { Command, CommandHeading, CommandInput, CommandItem, CommandItems, Modal, modal } from '@/components/ui';
import { type Appearance, applyAppearance } from '@/lib/appearance';
import { openMediaGallery } from '@/lib/media';
import { type RecentItem, recentItems, rememberVisit } from './recent';
import type { SearchGroup, SearchProvider } from './search';

const props = defineProps<{ search: SearchProvider }>();

const page = usePage();
const query = ref('');
const groups = ref<SearchGroup[]>([]);
const answered = ref<string | null>(null);
const openFirst = ref(false);
const command = useTemplateRef('command');
const recent = ref<RecentItem[]>(recentItems());

const shown = computed<SearchGroup[]>(() => {
    if (query.value.trim() !== '') {
        return groups.value;
    }

    const items = recent.value
        .filter((item) => item.url !== page.url)
        .map((item) => ({ ...item, description: 'Recent', icon: 'clock' as const }));

    return items.length ? [{ heading: 'Recent', items }, ...groups.value] : groups.value;
});

let timer: ReturnType<typeof setTimeout> | undefined;
let request = 0;

async function load(term: string) {
    const current = ++request;
    const result = await props.search(term.trim());

    if (current === request) {
        groups.value = result;
        answered.value = term.trim();
        await nextTick();
        settle();
    }
}

function settle() {
    const [first] = shown.value.flatMap((group) => group.items);

    if (openFirst.value && first) {
        open(first.url);
    } else {
        command.value?.highlightFirst();
    }

    openFirst.value = false;
}

function enter(event: KeyboardEvent) {
    if (event.target instanceof HTMLInputElement && !event.isComposing && query.value.trim() !== answered.value) {
        event.preventDefault();
        event.stopPropagation();
        openFirst.value = true;
    }
}

watch(
    query,
    (term) => {
        openFirst.value = false;
        clearTimeout(timer);
        timer = setTimeout(() => void load(term), 250);
    },
    { immediate: true },
);

function switchAppearance() {
    const next: Appearance = document.documentElement.classList.contains('dark') ? 'light' : 'dark';
    applyAppearance(next);
    router.put('/admin/account/appearance', { appearance: next }, { preserveScroll: true, preserveState: true });
}

function open(target: string) {
    modal('admin-search').close();

    if (target === '#media') {
        openMediaGallery();
    } else if (target === '#appearance') {
        switchAppearance();
    } else if (target.endsWith('#add-new')) {
        router.visit(target.slice(0, -'#add-new'.length), {
            onSuccess: () => void nextTick(() => modal('add-new').show()),
        });
    } else {
        router.visit(target);
    }
}

function reset() {
    openFirst.value = false;
    query.value = '';
    recent.value = recentItems();
}

let stopListening: (() => void) | undefined;

onMounted(() => {
    stopListening = router.on('navigate', () => {
        const url = location.pathname;
        setTimeout(() => {
            if (location.pathname === url) {
                rememberVisit(url, document.title);
                recent.value = recentItems();
            }
        }, 300);
    });
});

onBeforeUnmount(() => stopListening?.());
</script>

<template>
    <Modal
        name="admin-search"
        label="Search"
        variant="bare"
        class="top-24 w-[calc(100vw-2rem)] max-w-xl translate-y-0 sm:w-full"
        @close="reset"
    >
        <Command ref="command" class="w-full" @select="open" @keydown.enter.capture="enter">
            <CommandInput v-model="query" placeholder="Search pages, messages, orders, bookings…" closable />
            <CommandItems>
                <template v-for="group in shown" :key="group.heading">
                    <CommandHeading>{{ group.heading }}</CommandHeading>
                    <CommandItem
                        v-for="item in group.items"
                        :key="`${group.heading}:${item.url}`"
                        :value="item.url"
                        :icon="item.icon"
                        :description="item.description"
                    >
                        {{ item.label }}
                    </CommandItem>
                </template>
                <div
                    v-if="shown.length === 0"
                    class="flex h-10 items-center justify-center text-sm font-medium text-zinc-500 dark:text-zinc-300"
                >
                    No results found
                </div>
            </CommandItems>
        </Command>
    </Modal>
</template>
