<script setup lang="ts">
import { computed } from 'vue';
import { Button } from '@/components/ui';
import type { SaveMode } from '@/lib/saving';

const props = defineProps<{
    mode: SaveMode;
    saving: boolean;
    previewing: boolean;
    preview: boolean;
    draft: boolean;
    back: string;
}>();

defineEmits<{ preview: []; publish: []; saveDraft: [] }>();

const labels: Record<SaveMode, string> = {
    changes: 'Publish changes',
    publish: 'Publish',
    schedule: 'Schedule',
    save: 'Save',
};

const publishing = computed(() => props.mode === 'publish' && props.draft);
const twoWays = computed(() => props.mode === 'changes' || publishing.value);
</script>

<template>
    <div
        class="fixed inset-x-0 bottom-0 z-20 flex gap-2 border-t border-zinc-200 bg-white px-4 pt-3 pb-[max(0.75rem,env(safe-area-inset-bottom))] md:static md:z-auto md:grid md:grid-cols-2 md:gap-4 md:border-0 md:bg-transparent md:p-0 dark:border-zinc-700 dark:bg-zinc-800 dark:md:bg-transparent"
        data-editor-actions
    >
        <Button
            v-if="preview"
            type="button"
            variant="filled"
            icon="eye"
            :loading="previewing"
            class="max-md:px-3 md:col-span-2"
            @click="$emit('preview')"
            ><span class="max-md:sr-only">Preview</span></Button
        >
        <Button
            :type="publishing ? 'button' : 'submit'"
            variant="primary"
            icon="check"
            :loading="saving"
            :data-save="twoWays ? undefined : ''"
            :class="['max-md:order-last max-md:flex-1 max-md:px-3', twoWays && 'md:col-span-2']"
            @click="publishing && $emit('publish')"
            >{{ labels[mode] }}</Button
        >
        <Button
            v-if="twoWays"
            :type="publishing ? 'submit' : 'button'"
            variant="filled"
            icon="document-text"
            :disabled="saving"
            data-save
            class="max-md:flex-1 max-md:px-3"
            @click="!publishing && $emit('saveDraft')"
            >Save draft</Button
        >
        <Button :href="back" variant="filled" icon="arrow-left" class="max-md:hidden">Back</Button>
    </div>
</template>
