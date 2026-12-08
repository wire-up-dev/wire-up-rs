<script setup lang="ts">
import { useId } from 'vue';
import { cn } from '@/lib/cn';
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

const id = useId();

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
            :aria-invalid="error ? 'true' : undefined"
            :class="
                cn(
                    'w-full rounded-lg border border-zinc-200 border-b-zinc-300/80 bg-white px-3 py-2 text-base text-zinc-700 shadow-xs placeholder:text-zinc-400 sm:text-sm dark:border-white/10 dark:bg-white/10 dark:text-zinc-300 dark:placeholder:text-zinc-500',
                    'focus:ring-2 focus:ring-accent focus:ring-offset-2 focus:ring-offset-accent-foreground focus:outline-hidden',
                    'disabled:opacity-75 disabled:shadow-none',
                    error && 'border-red-500 dark:border-red-500',
                    resizes[resize],
                )
            "
        />
        <FieldError :message="error" />
    </Field>
</template>
