<script setup lang="ts">
import { computed } from 'vue';
import MediaSelector from '@/components/admin/MediaSelector.vue';
import type { CropVariant, MediaKind, MediaValue } from '@/lib/media';
import { setFieldValue } from './fields';

const props = defineProps<{
    target: Record<string, unknown>;
    field: string;
    label: string;
    types: MediaKind[];
    multiple?: boolean;
    withCaption?: boolean;
    crops?: Record<string, CropVariant>;
}>();

const items = computed<MediaValue[]>({
    get: () => {
        const value = props.target[props.field];

        if (Array.isArray(value)) {
            return value as MediaValue[];
        }

        return value && typeof value === 'object' ? [value as MediaValue] : [];
    },
    set: (value: MediaValue[]) => {
        setFieldValue(props.target, props.field, props.multiple ? value : (value[0] ?? null));
    },
});
</script>

<template>
    <MediaSelector
        v-model="items"
        :label="label"
        :types="types"
        :multiple="multiple"
        :with-caption="withCaption"
        :crops="crops"
    />
</template>
