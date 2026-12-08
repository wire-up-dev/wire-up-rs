<script setup lang="ts">
import type { DateValue } from '@internationalized/date';
import { computed } from 'vue';
import { monthNames } from './date';
import Icon from './Icon.vue';

const props = defineProps<{
    heading: string;
    selectableHeader?: boolean;
    placeholder?: DateValue;
}>();

const emit = defineEmits<{ prev: []; next: []; month: [month: number]; year: [year: number] }>();

const years = computed(() => {
    const current = props.placeholder?.year ?? new Date().getFullYear();

    return Array.from({ length: 121 }, (_, index) => current - 100 + index);
});

const selectClass =
    'h-7 appearance-none rounded-md border-0 bg-transparent py-0 pr-5 pl-1.5 text-sm font-medium text-zinc-800 hover:bg-zinc-800/5 focus:ring-2 focus:ring-accent focus:outline-hidden dark:text-white dark:hover:bg-white/10';
</script>

<template>
    <div class="flex items-center justify-between gap-2">
        <button
            type="button"
            class="inline-flex size-7 items-center justify-center rounded-md text-zinc-500 hover:bg-zinc-800/5 hover:text-zinc-800 dark:hover:bg-white/10 dark:hover:text-white"
            aria-label="Previous month"
            @click="emit('prev')"
        >
            <Icon name="chevron-left" variant="micro" />
        </button>
        <div v-if="selectableHeader && placeholder" class="flex items-center gap-1">
            <div class="relative">
                <select
                    :value="placeholder.month"
                    :class="selectClass"
                    aria-label="Month"
                    @change="emit('month', Number(($event.target as HTMLSelectElement).value))"
                >
                    <option v-for="(name, index) in monthNames" :key="name" :value="index + 1">{{ name }}</option>
                </select>
                <Icon
                    name="chevron-down"
                    variant="micro"
                    class="pointer-events-none absolute top-1/2 right-1 -translate-y-1/2 text-zinc-400"
                />
            </div>
            <div class="relative">
                <select
                    :value="placeholder.year"
                    :class="selectClass"
                    aria-label="Year"
                    @change="emit('year', Number(($event.target as HTMLSelectElement).value))"
                >
                    <option v-for="year in years" :key="year" :value="year">{{ year }}</option>
                </select>
                <Icon
                    name="chevron-down"
                    variant="micro"
                    class="pointer-events-none absolute top-1/2 right-1 -translate-y-1/2 text-zinc-400"
                />
            </div>
        </div>
        <div v-else class="text-sm font-medium text-zinc-800 dark:text-white">{{ heading }}</div>
        <button
            type="button"
            class="inline-flex size-7 items-center justify-center rounded-md text-zinc-500 hover:bg-zinc-800/5 hover:text-zinc-800 dark:hover:bg-white/10 dark:hover:text-white"
            aria-label="Next month"
            @click="emit('next')"
        >
            <Icon name="chevron-right" variant="micro" />
        </button>
    </div>
</template>
