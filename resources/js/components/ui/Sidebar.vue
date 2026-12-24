<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue';
import { cn } from '@/lib/cn';
import { closeSidebar, desktop, isDesktop, sidebar, toggleSidebarCollapsed } from '@/lib/sidebar';

const props = withDefaults(
    defineProps<{
        sticky?: boolean;
        collapsible?: boolean;
        class?: string;
    }>(),
    { sticky: true, collapsible: true },
);

const hovered = ref(false);
const collapsed = computed(() => props.collapsible && sidebar.collapsed);

function expandFromBar(event: MouseEvent) {
    const target = event.target as HTMLElement | null;

    if (collapsed.value && isDesktop() && !target?.closest('a, button, input, [role="menu"]')) {
        toggleSidebarCollapsed();
    }
}

const panel = useTemplateRef<HTMLElement>('panel');
let returnTo: HTMLElement | null = null;

watch(
    () => sidebar.mobileOpen,
    async (open) => {
        if (open) {
            returnTo = document.activeElement as HTMLElement | null;
        }

        await nextTick();

        if (!open) {
            returnTo?.focus();
            returnTo = null;

            return;
        }

        const links = [...(panel.value?.querySelectorAll<HTMLElement>('nav a, nav button') ?? [])].filter((link) =>
            link.checkVisibility(),
        );
        (links.find((link) => link.ariaCurrent === 'page') ?? links[0])?.focus();
    },
);

function closeOnDesktop(event: MediaQueryListEvent) {
    if (event.matches) {
        closeSidebar();
    }
}

let stopListening: (() => void) | undefined;

onMounted(() => {
    stopListening = router.on('navigate', closeSidebar);
    desktop().addEventListener('change', closeOnDesktop);
});

onBeforeUnmount(() => {
    stopListening?.();
    desktop().removeEventListener('change', closeOnDesktop);
});
</script>

<template>
    <Transition
        enter-active-class="transition-opacity duration-200"
        enter-from-class="opacity-0"
        leave-active-class="transition-opacity duration-150"
        leave-to-class="opacity-0"
    >
        <div
            v-if="sidebar.mobileOpen"
            class="fixed inset-0 z-40 bg-zinc-900/30 backdrop-blur-[1px] lg:hidden"
            @click="closeSidebar"
        />
    </Transition>
    <aside
        id="admin-navigation"
        ref="panel"
        :role="sidebar.mobileOpen ? 'dialog' : undefined"
        :aria-modal="sidebar.mobileOpen ? 'true' : undefined"
        :aria-label="sidebar.mobileOpen ? 'Navigation' : undefined"
        :data-collapsed="collapsed ? '' : undefined"
        :data-peek="collapsed && hovered ? '' : undefined"
        :class="
            cn(
                'group/sidebar fixed inset-y-0 start-0 z-50 flex w-64 shrink-0 flex-col gap-4 overflow-y-auto overscroll-contain p-4 duration-200 motion-reduce:transition-none lg:visible lg:static lg:z-auto lg:translate-x-0',
                sidebar.mobileOpen
                    ? 'translate-x-0 transition-transform'
                    : 'invisible -translate-x-full transition-[transform,visibility]',
                sticky && 'lg:sticky lg:top-0 lg:h-dvh',
                collapsed && 'lg:w-14 lg:cursor-e-resize lg:px-2',
                props.class,
            )
        "
        @mouseenter="hovered = true"
        @mouseleave="hovered = false"
        @click="expandFromBar"
        @keydown.esc="closeSidebar"
    >
        <slot />
    </aside>
</template>
