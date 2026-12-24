<script setup lang="ts">
import { computed } from 'vue';
import { useField } from '@/lib/field';
import DateRangePicker from './DateRangePicker.vue';
import type { DateRangeStrings } from './date';
import Description from './Description.vue';
import Field from './Field.vue';
import FieldError from './FieldError.vue';
import Label from './Label.vue';
import SingleDatePicker from './SingleDatePicker.vue';

defineOptions({ inheritAttrs: false });

const props = withDefaults(
    defineProps<{
        mode?: 'single' | 'range';
        label?: string;
        description?: string;
        badge?: string;
        error?: string;
        min?: string;
        max?: string;
        presets?: string;
        placeholder?: string;
        selectableHeader?: boolean;
        withToday?: boolean;
        clearable?: boolean;
        months?: number;
        locale?: string;
        size?: 'base' | 'sm';
        disabled?: boolean;
        class?: string;
    }>(),
    { mode: 'single', size: 'base', months: 2 },
);

const model = defineModel<string | DateRangeStrings | null>({ default: null });

const { id, errorId, invalid, describedBy } = useField(() => props.error);

const single = computed({
    get: (): string | null => (typeof model.value === 'string' && model.value !== '' ? model.value : null),
    set: (next: string | null) => {
        model.value = next;
    },
});

const range = computed({
    get: (): DateRangeStrings | null => (model.value && typeof model.value === 'object' ? model.value : null),
    set: (next: DateRangeStrings | null) => {
        model.value = next;
    },
});
</script>

<template>
    <Field :class="props.class">
        <Label v-if="label" :for="id" :badge="badge">{{ label }}</Label>
        <Description v-if="description">{{ description }}</Description>

        <SingleDatePicker
            v-if="mode === 'single'"
            :id="id"
            :label="label ?? ($attrs['aria-label'] as string | undefined)"
            :described-by="describedBy"
            v-model="single"
            :min="min"
            :max="max"
            :locale="locale"
            :placeholder="placeholder"
            :size="size"
            :selectable-header="selectableHeader"
            :with-today="withToday"
            :clearable="clearable"
            :disabled="disabled"
            :invalid="invalid"
        />

        <DateRangePicker
            v-else
            :id="id"
            :label="label ?? ($attrs['aria-label'] as string | undefined)"
            :described-by="describedBy"
            v-model="range"
            :min="min"
            :max="max"
            :presets="presets"
            :months="months"
            :locale="locale"
            :placeholder="placeholder"
            :size="size"
            :clearable="clearable"
            :disabled="disabled"
            :invalid="invalid"
        />

        <FieldError :id="errorId" :message="error" />
    </Field>
</template>
