<script setup lang="ts">
import { cn } from '@/lib/cn';

const props = withDefaults(defineProps<{ color?: string; class?: string }>(), { color: 'zinc' });

const dots: Record<string, string> = {
    red: 'bg-red-500 dark:bg-red-400',
    orange: 'bg-orange-500 dark:bg-orange-400',
    amber: 'bg-amber-500 dark:bg-amber-400',
    yellow: 'bg-yellow-500 dark:bg-yellow-400',
    lime: 'bg-lime-500 dark:bg-lime-400',
    green: 'bg-green-500 dark:bg-green-400',
    emerald: 'bg-emerald-500 dark:bg-emerald-400',
    teal: 'bg-teal-500 dark:bg-teal-400',
    cyan: 'bg-cyan-500 dark:bg-cyan-400',
    sky: 'bg-sky-500 dark:bg-sky-400',
    blue: 'bg-blue-500 dark:bg-blue-400',
    indigo: 'bg-indigo-500 dark:bg-indigo-400',
    violet: 'bg-violet-500 dark:bg-violet-400',
    purple: 'bg-purple-500 dark:bg-purple-400',
    fuchsia: 'bg-fuchsia-500 dark:bg-fuchsia-400',
    pink: 'bg-pink-500 dark:bg-pink-400',
    rose: 'bg-rose-500 dark:bg-rose-400',
};
</script>

<template>
    <span
        :class="
            cn(
                'inline-flex items-center gap-1.5 rounded-full border border-zinc-200 bg-white px-2 py-0.5 text-xs font-medium whitespace-nowrap text-zinc-700 [print-color-adjust:exact] dark:border-white/10 dark:bg-white/5 dark:text-zinc-200',
                props.class,
            )
        "
        data-status-badge
    >
        <span
            :class="cn('size-1.5 shrink-0 rounded-full', dots[props.color] ?? 'bg-zinc-400 dark:bg-zinc-500')"
            aria-hidden="true"
        />
        <slot />
    </span>
</template>
