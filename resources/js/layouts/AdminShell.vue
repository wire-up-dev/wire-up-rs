<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { onBeforeUnmount, onMounted } from 'vue';
import AdminSearch from '@/components/admin/AdminSearch.vue';
import MediaLibrary from '@/components/admin/MediaLibrary.vue';
import RecordLibrary from '@/components/admin/RecordLibrary.vue';
import type { SearchGroup } from '@/components/admin/search';
import { ToastGroup } from '@/components/ui';
import { UNSAVED_CHANGES, hasUnsavedChanges } from '@/lib/dirty';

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

onMounted(() => {
    window.addEventListener('beforeunload', beforeUnload);
    removeBefore = router.on('before', (event) => {
        const visit = event.detail.visit;

        if (visit.method === 'get' && !visit.preserveState && hasUnsavedChanges() && !window.confirm(UNSAVED_CHANGES)) {
            event.preventDefault();
        }
    });
});

onBeforeUnmount(() => {
    window.removeEventListener('beforeunload', beforeUnload);
    removeBefore?.();
});
</script>

<template>
    <slot />
    <ToastGroup />
    <AdminSearch :search="search" />
    <MediaLibrary />
    <RecordLibrary />
</template>
