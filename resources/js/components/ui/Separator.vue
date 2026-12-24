<script setup lang="ts">
import { cn } from '@/lib/cn';

const props = withDefaults(
    defineProps<{
        variant?: 'default' | 'subtle';
        vertical?: boolean;
        text?: string;
        class?: string;
    }>(),
    { variant: 'default' },
);

const colors = {
    default: 'border-zinc-800/15 dark:border-white/20',
    subtle: 'border-zinc-800/10 dark:border-white/10',
};
</script>

<template>
    <div v-if="text" :class="cn('flex items-center gap-3', props.class)" role="separator">
        <div :class="cn('flex-1 border-t', colors[variant])" />
        <span class="text-sm text-zinc-500 dark:text-zinc-300">{{ text }}</span>
        <div :class="cn('flex-1 border-t', colors[variant])" />
    </div>
    <div
        v-else
        :class="cn(vertical ? 'h-auto self-stretch border-l' : 'w-full border-t', colors[variant], props.class)"
        role="separator"
    />
</template>
