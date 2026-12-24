<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { computed, inject } from 'vue';
import { cn } from '@/lib/cn';
import { sidebar } from '@/lib/sidebar';
import Icon from './Icon.vue';
import type { IconName } from './icons';
import { sidebarFlyoutKey } from './sidebar';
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

const inFlyout = inject(sidebarFlyoutKey, false);

const prefetches = computed(() => (props.href && !props.external ? { prefetch: true } : {}));

const hasBadge = () => props.badge !== null && props.badge !== undefined && props.badge !== '';
</script>

<template>
    <component
        :is="href ? (external ? 'a' : Link) : 'button'"
        v-if="inFlyout"
        :href="href"
        :type="href ? undefined : 'button'"
        :target="external ? '_blank' : undefined"
        v-bind="prefetches"
        :aria-current="current ? 'page' : undefined"
        :class="
            cn(
                'flex w-full items-center rounded-md px-2 py-1.5 text-start text-sm font-medium text-zinc-800 select-none hover:bg-zinc-50 focus:outline-hidden dark:text-white dark:hover:bg-zinc-600',
                current && 'bg-zinc-50 dark:bg-zinc-600',
            )
        "
        @click="emit('click')"
    >
        <span class="flex-1 truncate"><slot /></span>
        <span v-if="hasBadge()" class="ms-auto ps-2 text-xs text-zinc-500 dark:text-zinc-300">{{ badge }}</span>
    </component>
    <Tooltip v-else :content="sidebar.collapsed ? label : undefined" position="right">
        <component
            :is="href ? (external ? 'a' : Link) : 'button'"
            :href="href"
            :type="href ? undefined : 'button'"
            :target="external ? '_blank' : undefined"
            v-bind="prefetches"
            :aria-current="current ? 'page' : undefined"
            :data-current="current ? '' : undefined"
            :class="
                cn(
                    'relative my-px flex h-8 w-full items-center gap-3 rounded-lg border border-transparent px-3 py-0 text-start text-zinc-500 max-lg:h-10 dark:text-white/80',
                    'hover:bg-zinc-800/5 hover:text-zinc-800 dark:hover:bg-white/[7%] dark:hover:text-white',
                    current &&
                        'border-zinc-200 bg-white text-(--color-accent-content) hover:bg-white hover:text-(--color-accent-content) dark:border-transparent dark:bg-white/[7%] dark:hover:bg-white/[7%]',
                    hasBadge() && 'pe-1.5 group-data-[collapsed]/sidebar:lg:pe-0',
                    'group-data-[collapsed]/sidebar:lg:w-10 group-data-[collapsed]/sidebar:lg:justify-center group-data-[collapsed]/sidebar:lg:px-0',
                    props.class,
                )
            "
            @click="emit('click')"
        >
            <Icon
                v-if="icon"
                :name="icon"
                variant="outline"
                :class="cn('size-4 shrink-0 transition-colors', current && 'text-brand')"
            />
            <span class="flex-1 truncate text-sm font-medium group-data-[collapsed]/sidebar:lg:hidden"><slot /></span>
            <span
                v-if="hasBadge()"
                class="min-w-5 rounded-sm bg-zinc-400/15 px-1 py-0.5 text-center text-xs font-medium text-zinc-700 group-data-[collapsed]/sidebar:lg:hidden dark:bg-zinc-400/40 dark:text-zinc-200"
            >
                {{ badge }}
            </span>
        </component>
    </Tooltip>
</template>
