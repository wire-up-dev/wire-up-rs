<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { cn } from '@/lib/cn';
import Icon from './Icon.vue';
import type { IconName } from './icons';

const props = defineProps<{
    href?: string;
    icon?: IconName;
    separator?: 'chevron' | 'slash';
    class?: string;
}>();
</script>

<template>
    <li :class="cn('flex min-w-0 items-center gap-1.5', props.class)">
        <span class="hidden text-zinc-400 [li+li>&]:inline-flex" aria-hidden="true">
            <template v-if="separator === 'slash'">/</template>
            <Icon v-else name="chevron-right" variant="micro" />
        </span>
        <component
            :is="href ? Link : 'span'"
            :href="href"
            :aria-current="href ? undefined : 'page'"
            :class="
                cn(
                    'inline-flex min-w-0 items-center gap-1.5 truncate',
                    href
                        ? 'text-zinc-500 hover:text-zinc-800 dark:text-zinc-400 dark:hover:text-white'
                        : 'font-medium text-zinc-800 dark:text-white',
                )
            "
        >
            <Icon v-if="icon" :name="icon" variant="mini" />
            <slot />
        </component>
    </li>
</template>
