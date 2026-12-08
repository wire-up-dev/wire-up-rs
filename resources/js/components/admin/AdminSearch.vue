<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { ref, watch } from 'vue';
import { Command, CommandHeading, CommandInput, CommandItem, CommandItems, Modal, modal } from '@/components/ui';
import type { SearchGroup, SearchProvider } from './search';

const props = defineProps<{ search: SearchProvider }>();

const query = ref('');
const groups = ref<SearchGroup[]>([]);

let timer: ReturnType<typeof setTimeout> | undefined;
let request = 0;

async function load(term: string) {
    const current = ++request;
    const result = await props.search(term.trim());

    if (current === request) {
        groups.value = result;
    }
}

watch(
    query,
    (term) => {
        clearTimeout(timer);
        timer = setTimeout(() => void load(term), 250);
    },
    { immediate: true },
);

function open(url: string) {
    modal('admin-search').close();
    router.visit(url);
}

function reset() {
    query.value = '';
}
</script>

<template>
    <Modal name="admin-search" variant="bare" class="top-24 w-full max-w-xl translate-y-0" @close="reset">
        <Command @select="open">
            <CommandInput v-model="query" placeholder="Search pages, records, users, settings…" closable />
            <CommandItems>
                <template v-for="group in groups" :key="group.heading">
                    <CommandHeading>{{ group.heading }}</CommandHeading>
                    <CommandItem
                        v-for="item in group.items"
                        :key="item.url"
                        :value="item.url"
                        :icon="item.icon"
                        :description="item.description"
                    >
                        {{ item.label }}
                    </CommandItem>
                </template>
                <div
                    v-if="groups.length === 0"
                    class="flex h-10 items-center justify-center text-sm font-medium text-zinc-500 dark:text-zinc-400"
                >
                    No results found
                </div>
            </CommandItems>
        </Command>
    </Modal>
</template>
