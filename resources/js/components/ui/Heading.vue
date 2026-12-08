<script setup lang="ts">
import { computed } from 'vue';
import { cn } from '@/lib/cn';

const props = withDefaults(
    defineProps<{
        size?: 'base' | 'lg' | 'xl';
        level?: 1 | 2 | 3 | 4;
        class?: string;
    }>(),
    { size: 'base' },
);

const sizes = {
    base: 'text-sm font-medium',
    lg: 'text-base font-medium',
    xl: 'text-2xl font-medium',
};

const tag = computed(() => (props.level ? `h${props.level}` : 'div'));
</script>

<template>
    <component :is="tag" :class="cn('text-zinc-800 dark:text-white', sizes[size], props.class)">
        <slot />
    </component>
</template>
