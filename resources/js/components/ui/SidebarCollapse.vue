<script setup lang="ts">
import { closeSidebar, isDesktop, sidebar, toggleSidebarCollapsed } from '@/lib/sidebar';
import { computed } from 'vue';
import Tooltip from './Tooltip.vue';

const label = computed(() => (sidebar.mobileOpen ? 'Close navigation' : 'Toggle sidebar'));

function toggle() {
    if (isDesktop()) {
        toggleSidebarCollapsed();
    } else {
        closeSidebar();
    }
}
</script>

<template>
    <div
        class="flex h-8 w-10 shrink-0 items-center justify-center lg:-me-2 group-data-[collapsed]/sidebar:lg:absolute group-data-[collapsed]/sidebar:lg:me-0 group-data-[collapsed]/sidebar:lg:opacity-0 group-data-[peek]/sidebar:lg:opacity-100 group-data-[collapsed]/sidebar:lg:has-focus-visible:opacity-100"
    >
        <Tooltip :content="label" position="right">
            <button
                type="button"
                :aria-label="label"
                :aria-expanded="sidebar.mobileOpen || !sidebar.collapsed"
                class="relative inline-flex size-10 items-center justify-center rounded-lg text-zinc-500 hover:bg-zinc-800/5 hover:text-zinc-800 group-data-[collapsed]/sidebar:lg:cursor-e-resize dark:text-zinc-400 dark:hover:bg-white/15 dark:hover:text-white rtl:rotate-180"
                @click="toggle"
            >
                <svg width="20" height="20" viewBox="0 0 20 20" fill="none" aria-hidden="true">
                    <path
                        d="M7.5 3.75V16.25M3.4375 16.25H16.5625C17.08 16.25 17.5 15.83 17.5 15.3125V4.6875C17.5 4.17 17.08 3.75 16.5625 3.75H3.4375C2.92 3.75 2.5 4.17 2.5 4.6875V15.3125C2.5 15.83 2.92 16.25 3.4375 16.25Z"
                        stroke="currentColor"
                        stroke-width="1.25"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                    />
                </svg>
            </button>
        </Tooltip>
    </div>
</template>
