<script setup lang="ts">
import type { ClassValue } from 'clsx';
import { cn } from '@/lib/cn';

const props = withDefaults(
    defineProps<{
        size?: 'base' | 'xs' | 'sm' | 'lg' | 'xl';
        variant?: 'default' | 'subtle' | 'strong';
        as?: 'div' | 'p' | 'span';
        class?: ClassValue;
    }>(),
    { size: 'base', variant: 'default', as: 'div' },
);

const sizes = { base: 'text-sm', xs: 'text-xs', sm: 'text-xs', lg: 'text-base', xl: 'text-lg' };

const variants = {
    default: 'text-zinc-500 dark:text-white/70',
    subtle: 'text-zinc-500 dark:text-white/70',
    strong: 'text-zinc-800 dark:text-white',
};
</script>

<template>
    <component :is="as" :class="cn('font-normal', sizes[size], variants[variant], props.class)">
        <slot />
    </component>
</template>
