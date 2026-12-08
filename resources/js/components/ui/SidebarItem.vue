<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { cn } from '@/lib/cn';
import { sidebar } from '@/lib/sidebar';
import Icon from './Icon.vue';
import type { IconName } from './icons';
import Tooltip from './Tooltip.vue';

const props = defineProps<{
    icon?: IconName;
    href?: string;
    current?: boolean;
    badge?: string | number | null;
    external?: boolean;
    label?: string;
    class?: string;
}>();

const emit = defineEmits<{ click: [] }>();
</script>

<template>
    <Tooltip :content="sidebar.collapsed ? label : undefined" position="right">
        <component
            :is="href ? (external ? 'a' : Link) : 'button'"
            :href="href"
            :type="href ? undefined : 'button'"
            :target="external ? '_blank' : undefined"
            :aria-current="current ? 'page' : undefined"
            :class="
                cn(
                    'flex w-full items-center gap-3 rounded-lg px-3 py-2 text-left text-sm font-medium text-zinc-500 hover:bg-zinc-800/5 hover:text-zinc-800 dark:text-zinc-400 dark:hover:bg-white/10 dark:hover:text-white',
                    current && 'bg-zinc-800/5 text-zinc-800 dark:bg-white/10 dark:text-white',
                    'group-data-[collapsed]/sidebar:lg:justify-center group-data-[collapsed]/sidebar:lg:px-0',
                    props.class,
                )
            "
            @click="emit('click')"
        >
            <Icon v-if="icon" :name="icon" variant="outline" class="size-5 shrink-0" />
            <span class="min-w-0 flex-1 truncate group-data-[collapsed]/sidebar:lg:hidden"><slot /></span>
            <span
                v-if="badge !== null && badge !== undefined && badge !== ''"
                class="rounded-full bg-zinc-800/10 px-1.5 py-0.5 text-xs font-medium text-zinc-700 group-data-[collapsed]/sidebar:lg:hidden dark:bg-white/15 dark:text-zinc-200"
            >
                {{ badge }}
            </span>
        </component>
    </Tooltip>
</template>
