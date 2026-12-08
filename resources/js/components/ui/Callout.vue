<script setup lang="ts">
import { computed } from 'vue';
import { cn } from '@/lib/cn';
import Icon from './Icon.vue';
import type { IconName } from './icons';

export type CalloutVariant = 'secondary' | 'success' | 'warning' | 'danger';

const props = withDefaults(
    defineProps<{
        variant?: CalloutVariant;
        heading?: string;
        text?: string;
        icon?: IconName;
        inline?: boolean;
        class?: string;
    }>(),
    { variant: 'secondary' },
);

const variants: Record<CalloutVariant, { box: string; icon: string; fallback: IconName }> = {
    secondary: {
        box: 'bg-zinc-50 border-zinc-200 dark:bg-zinc-700/50 dark:border-white/10',
        icon: 'text-zinc-500 dark:text-zinc-300',
        fallback: 'information-circle',
    },
    success: {
        box: 'bg-green-50 border-green-200 dark:bg-green-500/10 dark:border-green-500/30',
        icon: 'text-green-600 dark:text-green-400',
        fallback: 'check-circle',
    },
    warning: {
        box: 'bg-amber-50 border-amber-200 dark:bg-amber-500/10 dark:border-amber-500/30',
        icon: 'text-amber-600 dark:text-amber-400',
        fallback: 'exclamation-triangle',
    },
    danger: {
        box: 'bg-red-50 border-red-200 dark:bg-red-500/10 dark:border-red-500/30',
        icon: 'text-red-600 dark:text-red-400',
        fallback: 'exclamation-circle',
    },
};

const iconName = computed(() => props.icon ?? variants[props.variant].fallback);
</script>

<template>
    <div :class="cn('flex gap-3 rounded-lg border p-4', variants[variant].box, props.class)" role="status">
        <Icon :name="iconName" variant="mini" :class="cn('mt-0.5', variants[variant].icon)" />
        <div :class="cn('min-w-0 flex-1', inline ? 'flex flex-wrap items-center gap-x-2 gap-y-1' : 'grid gap-1')">
            <div v-if="heading || $slots.heading" class="text-sm font-medium text-zinc-800 dark:text-white">
                <slot name="heading">{{ heading }}</slot>
            </div>
            <div v-if="text || $slots.default" class="text-sm text-zinc-600 dark:text-zinc-300">
                <slot>{{ text }}</slot>
            </div>
            <div v-if="$slots.actions" class="mt-1 flex gap-2">
                <slot name="actions" />
            </div>
        </div>
    </div>
</template>
