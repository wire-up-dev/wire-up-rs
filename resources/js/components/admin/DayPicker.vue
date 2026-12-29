<script setup lang="ts">
import { computed } from 'vue';
import { DatePicker } from '@/components/ui';
import { instantOf, localDay } from '@/lib/time';

defineProps<{ label: string; description?: string; error?: string; min?: string; clearable?: boolean }>();

const model = defineModel<string | null>({ required: true });

const day = computed({
    get: () => localDay(model.value),
    set: (next) => (model.value = typeof next === 'string' ? instantOf(next) : null),
});
</script>

<template>
    <DatePicker
        v-model="day"
        :label="label"
        :description="description"
        :error="error"
        :min="min"
        :clearable="clearable"
        selectable-header
    />
</template>
