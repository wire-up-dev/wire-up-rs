<script setup lang="ts">
import { computed } from 'vue';
import EmptyState from '@/components/admin/EmptyState.vue';
import { Button } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { useAdmin } from '@/lib/admin';

const props = defineProps<{
    error: {
        status: number;
        message: string;
    };
}>();

const { admin } = useAdmin();

const shown = computed(() => {
    if (props.error.status === 404) {
        return { heading: 'Page not found', text: 'This address doesn’t exist in the admin, or the item was deleted.' };
    }
    if (props.error.status === 403) {
        return { heading: 'Access denied', text: 'Your role doesn’t include this page.' };
    }

    return { heading: 'Something went wrong', text: props.error.message };
});
</script>

<template>
    <AdminLayout v-if="admin" :title="shown.heading">
        <EmptyState icon="exclamation-triangle" :heading="shown.heading" :level="1" :text="shown.text">
            <Button href="/admin">Go to the dashboard</Button>
        </EmptyState>
    </AdminLayout>
    <div v-else class="flex min-h-screen items-center justify-center bg-white px-6 text-zinc-900">
        <main class="flex items-center gap-4 text-zinc-500">
            <span class="border-r border-zinc-900/10 pr-4 text-lg font-medium text-zinc-900">{{ error.status }}</span>
            <p class="text-sm">{{ error.message }}</p>
        </main>
    </div>
</template>
