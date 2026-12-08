<script setup lang="ts">
import { RadioGroupRoot } from 'reka-ui';
import { provide } from 'vue';
import { cn } from '@/lib/cn';
import Description from './Description.vue';
import Field from './Field.vue';
import FieldError from './FieldError.vue';
import Label from './Label.vue';
import { radioSizeKey, radioVariantKey, type RadioSize, type RadioVariant } from './radio';

const props = withDefaults(
    defineProps<{
        variant?: RadioVariant;
        size?: RadioSize;
        label?: string;
        description?: string;
        error?: string;
        disabled?: boolean;
        class?: string;
    }>(),
    { variant: 'default', size: 'base' },
);

const model = defineModel<string | number | null>();

provide(radioVariantKey, props.variant);
provide(radioSizeKey, props.size);
</script>

<template>
    <Field :class="props.class">
        <Label v-if="label">{{ label }}</Label>
        <Description v-if="description">{{ description }}</Description>
        <RadioGroupRoot
            v-model="model"
            :disabled="disabled"
            :class="
                cn(
                    variant === 'segmented'
                        ? 'inline-flex w-fit max-w-full gap-0.5 overflow-x-auto rounded-lg bg-zinc-800/5 p-1 dark:bg-white/10'
                        : 'grid gap-3',
                )
            "
        >
            <slot />
        </RadioGroupRoot>
        <FieldError :message="error" />
    </Field>
</template>
