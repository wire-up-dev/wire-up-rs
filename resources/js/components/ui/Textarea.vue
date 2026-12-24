<script setup lang="ts">
import { cn } from '@/lib/cn';
import { useField } from '@/lib/field';
import Description from './Description.vue';
import Field from './Field.vue';
import FieldError from './FieldError.vue';
import Label from './Label.vue';

defineOptions({ inheritAttrs: false });

const props = withDefaults(
    defineProps<{
        label?: string;
        description?: string;
        badge?: string;
        error?: string;
        placeholder?: string;
        rows?: number;
        resize?: 'vertical' | 'none' | 'both';
        disabled?: boolean;
        readonly?: boolean;
        required?: boolean;
        class?: string;
    }>(),
    { rows: 4, resize: 'vertical' },
);

const model = defineModel<string | null>();

const { id, errorId, invalid, describedBy } = useField(() => props.error);

const resizes = { vertical: 'resize-y', none: 'resize-none', both: 'resize' };
</script>

<template>
    <Field :class="props.class">
        <Label v-if="label" :for="id" :badge="badge">{{ label }}</Label>
        <Description v-if="description">{{ description }}</Description>
        <textarea
            v-bind="$attrs"
            :id="id"
            v-model="model"
            :rows="rows"
            :placeholder="placeholder"
            :disabled="disabled"
            :readonly="readonly"
            :required="required"
            :aria-invalid="invalid ? 'true' : undefined"
            :aria-describedby="describedBy"
            :class="
                cn(
                    'w-full rounded-lg border border-zinc-200 border-b-zinc-300/80 bg-white px-3 py-2 text-base text-zinc-700 shadow-xs placeholder:text-zinc-500 dark:placeholder:text-white/60 sm:text-sm dark:border-white/10 dark:bg-white/10 dark:text-zinc-300',
                    'disabled:opacity-75 disabled:shadow-none',
                    invalid && 'border-red-500 dark:border-red-500',
                    resizes[resize],
                )
            "
        />
        <FieldError :id="errorId" :message="error" />
    </Field>
</template>
