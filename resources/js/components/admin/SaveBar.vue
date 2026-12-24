<script setup lang="ts">
import { Button } from '@/components/ui';

defineProps<{ loading: boolean; sticky?: boolean }>();
</script>

<template>
    <div
        :class="[
            'flex flex-wrap items-center gap-2',
            sticky &&
                'sticky bottom-0 z-10 border-t border-zinc-200 bg-white py-3 pb-[max(0.75rem,env(safe-area-inset-bottom))] dark:border-zinc-700 dark:bg-zinc-800',
        ]"
        data-save-bar
    >
        <Button type="submit" variant="primary" icon="check" :loading="loading" data-save>Save</Button>
        <slot />
    </div>
</template>
