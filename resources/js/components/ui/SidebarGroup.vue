<script setup lang="ts">
import { ref } from 'vue';
import { cn } from '@/lib/cn';
import Icon from './Icon.vue';
import type { IconName } from './icons';

const props = withDefaults(
    defineProps<{
        heading: string;
        icon?: IconName;
        expandable?: boolean;
        expanded?: boolean;
        storage?: string;
        class?: string;
    }>(),
    { expanded: true },
);

function remembered(): boolean | null {
    if (!props.storage || typeof window === 'undefined') {
        return null;
    }

    const value = window.localStorage.getItem(props.storage);

    return value === null ? null : value === 'open';
}

const open = ref(props.expandable ? (remembered() ?? props.expanded) : true);

function toggle() {
    open.value = !open.value;

    if (props.storage && typeof window !== 'undefined') {
        window.localStorage.setItem(props.storage, open.value ? 'open' : 'closed');
    }
}
</script>

<template>
    <div :class="cn('grid gap-0.5', props.class)">
        <button
            v-if="expandable"
            type="button"
            class="flex w-full items-center gap-3 rounded-lg px-3 py-2 text-left text-sm font-medium text-zinc-500 hover:bg-zinc-800/5 hover:text-zinc-800 group-data-[collapsed]/sidebar:lg:justify-center group-data-[collapsed]/sidebar:lg:px-0 dark:text-zinc-400 dark:hover:bg-white/10 dark:hover:text-white"
            :aria-expanded="open"
            @click="toggle"
        >
            <slot name="icon">
                <Icon v-if="icon" :name="icon" variant="outline" class="size-5 shrink-0" />
            </slot>
            <span class="min-w-0 flex-1 truncate group-data-[collapsed]/sidebar:lg:hidden">{{ heading }}</span>
            <Icon
                name="chevron-down"
                variant="micro"
                :class="
                    cn(
                        'text-zinc-400 transition-transform group-data-[collapsed]/sidebar:lg:hidden',
                        open && 'rotate-180',
                    )
                "
            />
        </button>
        <div v-else class="px-3 pt-3 pb-1 text-xs font-medium text-zinc-400 group-data-[collapsed]/sidebar:lg:hidden">
            {{ heading }}
        </div>
        <div
            v-show="open"
            :class="cn('grid gap-0.5', expandable && 'group-data-[collapsed]/sidebar:lg:hidden', expandable && 'pl-3')"
        >
            <slot />
        </div>
    </div>
</template>
