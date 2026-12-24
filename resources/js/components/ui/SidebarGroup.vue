<script setup lang="ts">
import { PopoverAnchor, PopoverContent, PopoverPortal, PopoverRoot } from 'reka-ui';
import { onBeforeUnmount, ref, useTemplateRef } from 'vue';
import { cn } from '@/lib/cn';
import Icon from './Icon.vue';
import type { IconName } from './icons';
import SidebarFlyout from './SidebarFlyout.vue';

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

const flyout = ref<'closed' | 'hovered' | 'pinned'>('closed');
const flyoutButton = useTemplateRef<HTMLElement>('flyoutButton');
const flyoutLinks = useTemplateRef<HTMLElement>('flyoutLinks');
let leaving: ReturnType<typeof setTimeout> | undefined;

function enter() {
    clearTimeout(leaving);

    if (flyout.value === 'closed') {
        flyout.value = 'hovered';
    }
}

function leave() {
    clearTimeout(leaving);
    leaving = setTimeout(() => {
        if (flyout.value === 'hovered') {
            flyout.value = 'closed';
        }
    }, 150);
}

function focusFlyout() {
    flyoutLinks.value?.querySelector<HTMLElement>('a, button')?.focus();
}

function pin() {
    const before = flyout.value;
    flyout.value = before === 'pinned' ? 'closed' : 'pinned';

    if (before === 'hovered') {
        focusFlyout();
    }
}

function flyoutOpened(event: Event) {
    event.preventDefault();

    if (flyout.value === 'pinned') {
        focusFlyout();
    }
}

function flyoutEscaped() {
    if (flyout.value === 'pinned') {
        flyoutButton.value?.focus();
    }
}

function keepOnButton(event: Event) {
    if (flyoutButton.value?.contains(event.target as Node)) {
        event.preventDefault();
    }
}

onBeforeUnmount(() => clearTimeout(leaving));

const rowClasses =
    'my-px flex h-8 items-center rounded-lg border border-transparent text-zinc-500 hover:bg-zinc-800/5 hover:text-zinc-800 max-lg:h-10 dark:text-white/80 dark:hover:bg-white/[7%] dark:hover:text-white';
</script>

<template>
    <template v-if="expandable">
        <div :class="cn('group-data-[collapsed]/sidebar:lg:hidden', props.class)">
            <button type="button" :class="cn(rowClasses, 'w-full min-w-0')" :aria-expanded="open" @click="toggle">
                <span class="px-3">
                    <slot name="icon">
                        <Icon v-if="icon" :name="icon" variant="outline" class="size-4" />
                    </slot>
                </span>
                <span class="flex-1 truncate text-start text-sm font-medium">{{ heading }}</span>
                <span class="ps-3 pe-2.5">
                    <Icon
                        :name="open ? 'chevron-down' : 'chevron-right'"
                        variant="micro"
                        :class="cn('size-3', !open && 'rtl:rotate-180')"
                    />
                </span>
            </button>
            <div v-show="open" class="relative min-w-0 ps-7">
                <div class="absolute inset-y-[3px] start-0 ms-5 w-px bg-zinc-200 dark:bg-white/30" />
                <div class="flex flex-col">
                    <slot />
                </div>
            </div>
        </div>
        <PopoverRoot :open="flyout !== 'closed'" @update:open="(open) => !open && (flyout = 'closed')">
            <PopoverAnchor as-child>
                <button
                    ref="flyoutButton"
                    type="button"
                    :aria-label="heading"
                    :aria-expanded="flyout !== 'closed'"
                    :class="cn(rowClasses, 'hidden w-10 justify-center group-data-[collapsed]/sidebar:lg:flex')"
                    @mouseenter="enter"
                    @mouseleave="leave"
                    @click="pin"
                >
                    <slot name="icon">
                        <Icon v-if="icon" :name="icon" variant="outline" class="size-4" />
                    </slot>
                </button>
            </PopoverAnchor>
            <PopoverPortal>
                <PopoverContent
                    side="right"
                    align="start"
                    :side-offset="6"
                    :aria-label="heading"
                    class="z-50 min-w-48 rounded-lg border border-zinc-200 bg-white p-[.3125rem] shadow-xs outline-hidden dark:border-zinc-600 dark:bg-zinc-700"
                    @mouseenter="enter"
                    @mouseleave="leave"
                    @open-auto-focus="flyoutOpened"
                    @close-auto-focus.prevent
                    @escape-key-down="flyoutEscaped"
                    @interact-outside="keepOnButton"
                >
                    <div
                        class="flex w-full items-center p-2 pb-1 text-start text-xs font-medium text-zinc-500 dark:text-zinc-300"
                    >
                        {{ heading }}
                    </div>
                    <div ref="flyoutLinks">
                        <SidebarFlyout>
                            <slot />
                        </SidebarFlyout>
                    </div>
                </PopoverContent>
            </PopoverPortal>
        </PopoverRoot>
    </template>
    <div v-else :class="cn('flex flex-col group-data-[collapsed]/sidebar:lg:hidden', props.class)">
        <div class="truncate px-3 py-2 text-sm leading-none font-medium text-zinc-500">{{ heading }}</div>
        <div class="flex min-w-0 flex-col">
            <slot />
        </div>
    </div>
</template>
