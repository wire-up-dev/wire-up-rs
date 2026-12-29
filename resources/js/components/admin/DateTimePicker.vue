<script setup lang="ts">
import { computed, useId } from 'vue';
import { DatePicker, TimePicker } from '@/components/ui';

defineProps<{ label: string; clearable?: boolean }>();

const model = defineModel<string | null>({ required: true });

const FIRST_TIME = '09:00';

const timeId = useId();

const parts = computed(() => /^(\d{4}-\d{2}-\d{2})(?:[T ](\d{2}:\d{2}))?/.exec(model.value ?? ''));

const day = computed({
    get: () => parts.value?.[1] ?? null,
    set: (next) => {
        model.value = typeof next === 'string' ? `${next}T${parts.value?.[2] ?? FIRST_TIME}` : null;
    },
});

const time = computed({
    get: () => parts.value?.[2] ?? null,
    set: (next) => {
        if (day.value && next) {
            model.value = `${day.value}T${next}`;
        }
    },
});
</script>

<template>
    <div class="flex flex-wrap gap-2">
        <DatePicker
            v-model="day"
            :aria-label="`${label} date`"
            :clearable="clearable"
            selectable-header
            class="min-w-0 grow basis-52"
        />
        <TimePicker
            :id="timeId"
            v-model="time"
            :aria-label="`${label} time`"
            :interval="15"
            :start="FIRST_TIME"
            :disabled="day === null"
            class="min-w-0 grow basis-48"
        />
    </div>
</template>
