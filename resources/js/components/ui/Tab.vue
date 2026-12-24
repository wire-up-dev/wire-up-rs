<script setup lang="ts">
import { TabsTrigger } from 'reka-ui';
import { inject } from 'vue';
import { cn } from '@/lib/cn';
import Icon from './Icon.vue';
import type { IconName } from './icons';
import { tabsRegisterKey, tabsStyleKey, type TabsStyle, type TabsVariant } from './tabs';

const props = defineProps<{
    name: string;
    icon?: IconName;
    iconTrailing?: IconName;
    disabled?: boolean;
    class?: string;
}>();

const fallback: TabsStyle = { variant: 'default', size: 'base' };
const style = inject(tabsStyleKey, fallback);

inject(tabsRegisterKey, () => {})(props.name);

const variants: Record<TabsVariant, string> = {
    default:
        '-mb-px border-b-2 border-transparent px-1 text-zinc-500 hover:text-zinc-800 data-[state=active]:border-accent data-[state=active]:text-zinc-800 dark:text-zinc-300 dark:hover:text-white dark:data-[state=active]:text-white',
    segmented:
        'rounded-md px-3 text-zinc-600 hover:text-zinc-800 data-[state=active]:bg-white data-[state=active]:text-zinc-800 data-[state=active]:shadow-xs dark:text-zinc-300 dark:hover:text-white dark:data-[state=active]:bg-white/15 dark:data-[state=active]:text-white',
    pills: 'rounded-full px-3 text-zinc-500 hover:bg-zinc-800/5 hover:text-zinc-800 data-[state=active]:bg-zinc-800 data-[state=active]:text-white dark:text-zinc-400 dark:hover:bg-white/10 dark:hover:text-white dark:data-[state=active]:bg-white dark:data-[state=active]:text-zinc-800',
};

const sizes = {
    default: { base: 'py-2.5 text-sm', sm: 'py-2 text-xs' },
    segmented: { base: 'py-1.5 text-sm pointer-coarse:py-2.5', sm: 'py-1 text-xs pointer-coarse:py-3' },
    pills: { base: 'py-1.5 text-sm pointer-coarse:py-2.5', sm: 'py-1 text-xs pointer-coarse:py-3' },
};
</script>

<template>
    <TabsTrigger
        :value="name"
        :disabled="disabled"
        :class="
            cn(
                'inline-flex shrink-0 items-center gap-2 font-medium whitespace-nowrap data-[disabled]:opacity-50',
                variants[style.variant],
                sizes[style.variant][style.size],
                props.class,
            )
        "
    >
        <Icon v-if="icon" :name="icon" variant="mini" />
        <slot />
        <Icon v-if="iconTrailing" :name="iconTrailing" variant="mini" />
    </TabsTrigger>
</template>
