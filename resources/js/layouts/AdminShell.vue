<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { onBeforeUnmount, onMounted, watch } from 'vue';
import AdminSearch from '@/components/admin/AdminSearch.vue';
import DropToUpload from '@/components/admin/DropToUpload.vue';
import KeyboardShortcuts from '@/components/admin/KeyboardShortcuts.vue';
import MediaLibrary from '@/components/admin/MediaLibrary.vue';
import RecordLibrary from '@/components/admin/RecordLibrary.vue';
import SignedOut from '@/components/admin/SignedOut.vue';
import type { SearchGroup } from '@/components/admin/search';
import { ToastGroup } from '@/components/ui';
import { useAdmin } from '@/lib/admin';
import { applyAppearance } from '@/lib/appearance';
import { watchConnection } from '@/lib/connection';
import { focusFirstError } from '@/lib/field';
import { hasUnsavedChanges, unsavedChangesMessage } from '@/lib/dirty';
import { usePresence } from '@/lib/presence';
import { useShortcuts } from '@/lib/shortcuts';

const { admin } = useAdmin();
const shortcuts = useShortcuts(admin);
usePresence();

watch(
    () => admin.value?.user.appearance,
    (appearance) => appearance && applyAppearance(appearance),
    { immediate: true },
);

async function search(query: string): Promise<SearchGroup[]> {
    const response = await fetch(`/admin/search?q=${encodeURIComponent(query)}`, {
        headers: { Accept: 'application/json' },
    });

    if (!response.ok) {
        return [];
    }

    return ((await response.json()) as { groups: SearchGroup[] }).groups;
}

function beforeUnload(event: BeforeUnloadEvent) {
    if (hasUnsavedChanges()) {
        event.preventDefault();
    }
}

let removeBefore: (() => void) | undefined;
let removeError: (() => void) | undefined;
let stopWatching: (() => void) | undefined;

onMounted(() => {
    window.addEventListener('beforeunload', beforeUnload);
    stopWatching = watchConnection();
    removeError = router.on('error', () => {
        setTimeout(() => !document.querySelector('[role="dialog"]') && focusFirstError(), 60);
    });
    removeBefore = router.on('before', (event) => {
        const visit = event.detail.visit;

        if (
            visit.method === 'get' &&
            !visit.preserveState &&
            hasUnsavedChanges() &&
            !window.confirm(unsavedChangesMessage())
        ) {
            event.preventDefault();
        }
    });
});

onBeforeUnmount(() => {
    window.removeEventListener('beforeunload', beforeUnload);
    removeBefore?.();
    removeError?.();
    stopWatching?.();
});
</script>

<template>
    <slot />
    <ToastGroup />
    <AdminSearch :search="search" />
    <KeyboardShortcuts :shortcuts="shortcuts" />
    <DropToUpload />
    <MediaLibrary />
    <RecordLibrary />
    <SignedOut />
</template>
