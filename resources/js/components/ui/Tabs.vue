<script setup lang="ts">
import { TabsList } from 'reka-ui';
import { provide } from 'vue';
import { cn } from '@/lib/cn';
import { tabsStyleKey, type TabsSize, type TabsVariant } from './tabs';

const props = withDefaults(
    defineProps<{
        variant?: TabsVariant;
        size?: TabsSize;
        scrollable?: boolean;
        class?: string;
    }>(),
    { variant: 'default', size: 'base' },
);

provide(tabsStyleKey, { variant: props.variant, size: props.size });

const variants: Record<TabsVariant, string> = {
    default: 'flex gap-4 border-b border-zinc-200 dark:border-white/10',
    segmented: 'inline-flex gap-1 rounded-lg bg-zinc-800/5 p-1 dark:bg-white/10',
    pills: 'flex gap-1',
};
</script>

<template>
    <TabsList :class="cn(variants[variant], scrollable && 'overflow-x-auto', props.class)">
        <slot />
    </TabsList>
</template>
