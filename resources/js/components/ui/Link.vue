<script setup lang="ts">
import { Link as InertiaLink } from '@inertiajs/vue3';
import { computed } from 'vue';
import { cn } from '@/lib/cn';

const props = withDefaults(
    defineProps<{
        href?: string;
        external?: boolean;
        variant?: 'default' | 'subtle' | 'ghost';
        class?: string;
    }>(),
    { variant: 'default' },
);

const variants = {
    default:
        'text-zinc-800 dark:text-white underline decoration-zinc-800/30 dark:decoration-white/30 hover:decoration-current',
    subtle: 'text-zinc-500 dark:text-white/70 hover:text-zinc-800 dark:hover:text-white',
    ghost: 'text-zinc-800 dark:text-white hover:underline',
};

const tag = computed(() => (props.href && !props.external ? InertiaLink : props.href ? 'a' : 'button'));
</script>

<template>
    <component
        :is="tag"
        :href="href"
        :type="href ? undefined : 'button'"
        :target="external ? '_blank' : undefined"
        :rel="external ? 'noopener' : undefined"
        :class="cn('font-medium underline-offset-4', variants[variant], props.class)"
    >
        <slot />
    </component>
</template>
