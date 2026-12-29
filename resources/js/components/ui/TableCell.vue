<script setup lang="ts">
import { cn } from '@/lib/cn';

const props = withDefaults(
    defineProps<{
        align?: 'start' | 'center' | 'end';
        variant?: 'default' | 'strong';
        pinned?: boolean;
        class?: string;
    }>(),
    { align: 'start', variant: 'default' },
);

const aligns = { start: 'text-left', center: 'text-center', end: 'text-right' };
</script>

<template>
    <td
        :class="
            cn(
                'py-3 pr-3 pl-3 text-sm first:pl-0 last:pr-0',
                variant === 'strong' ? 'font-medium text-zinc-800 dark:text-white' : 'text-zinc-500 dark:text-zinc-300',
                aligns[align],
                pinned &&
                    'sticky -right-1 bg-(--row) before:pointer-events-none before:absolute before:inset-y-0 before:right-full before:w-3 before:bg-linear-to-l before:from-(--row) before:to-transparent',
                props.class,
            )
        "
    >
        <slot />
    </td>
</template>
