<script setup lang="ts">
import { computed } from 'vue';
import AutosaveStatus from '@/components/admin/AutosaveStatus.vue';
import { Button, Icon } from '@/components/ui';
import type { AutosaveStatus as AutosaveState } from '@/lib/autosave';
import { statusColors, type SaveMode, type StatusLabel } from '@/lib/saving';

const props = defineProps<{
    mode: SaveMode;
    saving: boolean;
    previewing: boolean;
    preview: boolean;
    draft: boolean;
    idle: boolean;
    back: string;
    status?: StatusLabel;
    autosave: AutosaveState;
    edited: string;
}>();

const emit = defineEmits<{ preview: []; publish: []; status: [] }>();

const labels: Record<SaveMode, string> = {
    changes: 'Publish changes',
    publish: 'Publish',
    schedule: 'Schedule',
    save: 'Save',
};

const twoWays = computed(() => props.mode === 'changes' || (props.mode === 'publish' && props.draft));

function publish(event: MouseEvent): void {
    if (twoWays.value) {
        event.preventDefault();
        emit('publish');
    }
}
</script>

<template>
    <div
        class="md:@container fixed inset-x-0 bottom-0 z-20 border-t border-zinc-200 bg-white px-4 pt-2 pb-[max(0.75rem,env(safe-area-inset-bottom))] md:static md:z-auto md:border-0 md:bg-transparent md:p-0 dark:border-zinc-700 dark:bg-zinc-800 dark:md:bg-transparent"
        data-editor-actions
    >
        <div class="mb-2 flex items-baseline justify-between gap-3 md:hidden">
            <button
                v-if="status"
                type="button"
                :aria-label="`${status.label}, change status`"
                :class="[
                    'relative flex shrink-0 cursor-pointer touch-target items-center gap-1 text-sm font-medium',
                    statusColors[status.color],
                ]"
                @click="$emit('status')"
            >
                {{ status.label }}
                <Icon name="chevron-down" variant="micro" />
            </button>
            <AutosaveStatus :status="autosave" :edited="edited" />
        </div>
        <div class="flex gap-2 md:grid md:grid-cols-2 md:gap-4">
            <Button
                v-if="preview"
                type="button"
                variant="filled"
                icon="eye"
                :loading="previewing"
                class="max-md:px-3 max-md:min-[24rem]:[&>svg]:hidden md:col-span-2"
                @click="$emit('preview')"
                ><span class="max-[24rem]:sr-only">Preview</span></Button
            >
            <Button
                :type="twoWays ? 'button' : 'submit'"
                :variant="idle ? 'filled' : 'primary'"
                icon="check"
                :loading="saving"
                :data-save="twoWays ? undefined : ''"
                :class="[
                    'max-md:order-last max-md:flex-1 max-md:px-3 max-[27rem]:[&>svg]:hidden',
                    twoWays && 'md:col-span-2',
                ]"
                @click="publish"
                >{{ labels[mode] }}</Button
            >
            <Button
                v-if="twoWays"
                type="submit"
                variant="filled"
                icon="document-text"
                :held="saving"
                data-save
                class="max-md:flex-1 max-md:px-3 max-[27rem]:[&>svg]:hidden @max-[16rem]:px-3 @max-[16rem]:[&>svg]:hidden"
                >Save draft</Button
            >
            <Button
                :href="back"
                variant="filled"
                icon="arrow-left"
                class="max-md:hidden @max-[16rem]:px-3 @max-[16rem]:[&>svg]:hidden"
                >Back</Button
            >
        </div>
    </div>
</template>
