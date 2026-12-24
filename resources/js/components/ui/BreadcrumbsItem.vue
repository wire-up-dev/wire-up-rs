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
    <li :class="cn('group/breadcrumb flex min-w-0 items-center text-sm font-medium', props.class)">
        <span class="mx-1 hidden text-zinc-300 dark:text-white/80 [li+li>&]:inline-flex" aria-hidden="true">
            <template v-if="separator === 'slash'">/</template>
            <Icon v-else name="chevron-right" variant="mini" class="rtl:rotate-180" />
        </span>
        <component
            :is="href ? Link : 'h1'"
            :href="href"
            :aria-current="href ? undefined : 'page'"
            :class="
                cn(
                    icon ? 'inline-flex min-w-0 items-center gap-1.5' : 'block min-w-0 truncate',
                    href
                        ? 'text-zinc-800 decoration-zinc-800/20 underline-offset-4 hover:underline dark:text-white'
                        : 'text-gray-500 dark:text-white/80',
                )
            "
        >
            <Icon v-if="icon" :name="icon" variant="mini" />
            <slot />
        </component>
    </li>
</template>
