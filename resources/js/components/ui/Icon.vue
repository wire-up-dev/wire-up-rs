<script setup lang="ts">
import { computed } from 'vue';
import { cn } from '@/lib/cn';
import { icons, type IconName, type IconVariant } from './icons';

const props = withDefaults(
    defineProps<{
        name: IconName;
        variant?: IconVariant;
        class?: string;
    }>(),
    { variant: 'outline' },
);

const component = computed(() => icons[props.variant][props.name]);

const sizes: Record<IconVariant, string> = {
    outline: 'size-6',
    solid: 'size-6',
    mini: 'size-5',
    micro: 'size-4',
};
</script>

<template>
    <component :is="component" :class="cn('shrink-0', sizes[variant], props.class)" aria-hidden="true" />
</template>
