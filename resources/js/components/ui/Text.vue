<script setup lang="ts">
import { cn } from '@/lib/cn';

const props = withDefaults(
    defineProps<{
        size?: 'base' | 'sm' | 'xs';
        variant?: 'default' | 'subtle' | 'strong';
        as?: 'div' | 'p' | 'span';
        class?: string;
    }>(),
    { size: 'base', variant: 'default', as: 'div' },
);

const sizes = { base: 'text-base', sm: 'text-sm', xs: 'text-xs' };

const variants = {
    default: 'text-zinc-500 dark:text-white/70',
    subtle: 'text-zinc-400 dark:text-white/50',
    strong: 'text-zinc-800 dark:text-white',
};
</script>

<template>
    <component :is="as" :class="cn(sizes[size], variants[variant], props.class)">
        <slot />
    </component>
</template>
