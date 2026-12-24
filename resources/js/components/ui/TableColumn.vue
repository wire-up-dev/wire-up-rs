<script setup lang="ts">
import { cn } from '@/lib/cn';
import Icon from './Icon.vue';

const props = withDefaults(
    defineProps<{
        align?: 'start' | 'center' | 'end';
        sortable?: boolean;
        sorted?: boolean;
        direction?: 'asc' | 'desc';
        class?: string;
    }>(),
    { align: 'start', direction: 'asc' },
);

const emit = defineEmits<{ sort: [] }>();

const aligns = { start: 'text-left', center: 'text-center', end: 'text-right' };
</script>

<template>
    <th
        scope="col"
        :class="
            cn(
                'py-3 pr-3 pl-3 text-sm font-medium text-zinc-800 first:pl-0 last:pr-0 dark:text-white',
                aligns[align],
                props.class,
            )
        "
        :aria-sort="sorted ? (direction === 'asc' ? 'ascending' : 'descending') : undefined"
    >
        <button
            v-if="sortable"
            type="button"
            :class="
                cn(
                    'group relative inline-flex touch-target-y items-center gap-1 hover:text-zinc-950 dark:hover:text-white',
                    align === 'end' && 'flex-row-reverse',
                )
            "
            @click="emit('sort')"
        >
            <span class="self-baseline"><slot /></span>
            <Icon
                :name="sorted ? (direction === 'asc' ? 'chevron-up' : 'chevron-down') : 'chevron-up-down'"
                variant="micro"
                :class="
                    sorted
                        ? 'text-zinc-800 dark:text-white'
                        : 'text-zinc-400 group-hover:text-zinc-600 dark:text-zinc-500 dark:group-hover:text-zinc-300'
                "
            />
        </button>
        <slot v-else />
    </th>
</template>
