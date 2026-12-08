<script setup lang="ts">
import { useId } from 'vue';
import { cn } from '@/lib/cn';
import Description from './Description.vue';
import Field from './Field.vue';
import FieldError from './FieldError.vue';
import Icon from './Icon.vue';
import Label from './Label.vue';

defineOptions({ inheritAttrs: false });

const props = withDefaults(
    defineProps<{
        label?: string;
        description?: string;
        badge?: string;
        error?: string;
        placeholder?: string;
        size?: 'base' | 'sm';
        disabled?: boolean;
        required?: boolean;
        class?: string;
    }>(),
    { size: 'base' },
);

const model = defineModel<string | number | null>();

const id = useId();

const sizes = { base: 'h-10 text-base sm:text-sm', sm: 'h-8 text-sm' };
</script>

<template>
    <Field :class="props.class">
        <Label v-if="label" :for="id" :badge="badge">{{ label }}</Label>
        <Description v-if="description">{{ description }}</Description>
        <div class="relative">
            <select
                v-bind="$attrs"
                :id="id"
                v-model="model"
                :disabled="disabled"
                :required="required"
                :aria-invalid="error ? 'true' : undefined"
                :class="
                    cn(
                        'w-full appearance-none rounded-lg border border-zinc-200 border-b-zinc-300/80 bg-white pr-10 pl-3 text-zinc-700 shadow-xs dark:border-white/10 dark:bg-white/10 dark:text-zinc-300',
                        'focus:ring-2 focus:ring-accent focus:ring-offset-2 focus:ring-offset-accent-foreground focus:outline-hidden',
                        'disabled:opacity-75 disabled:shadow-none',
                        error && 'border-red-500 dark:border-red-500',
                        sizes[size],
                    )
                "
            >
                <option v-if="placeholder" value="" disabled>{{ placeholder }}</option>
                <slot />
            </select>
            <Icon
                name="chevron-up-down"
                variant="mini"
                class="pointer-events-none absolute top-1/2 right-3 -translate-y-1/2 text-zinc-400"
            />
        </div>
        <FieldError :message="error" />
    </Field>
</template>
