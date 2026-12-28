<script setup lang="ts">
import { Description, Field, FieldError, Label } from '@/components/ui';

defineProps<{
    name: string;
    label: string;
    description?: string;
    layouts: { key: string; label: string }[];
    thumbnails: Record<string, string>;
    error?: string;
}>();

const layout = defineModel<string>({ required: true });
</script>

<template>
    <Field>
        <Label>{{ label }}</Label>
        <Description v-if="description">{{ description }}</Description>
        <div
            role="radiogroup"
            :aria-label="label"
            :class="['grid grid-cols-2 gap-3 sm:grid-cols-4', description && 'mt-2']"
        >
            <label v-for="choice in layouts" :key="choice.key" class="cursor-pointer">
                <input
                    v-model="layout"
                    type="radio"
                    :name="name"
                    :value="choice.key"
                    class="peer sr-only scroll-mb-32"
                />
                <div
                    class="overflow-hidden rounded-lg border-2 border-zinc-200 outline-offset-2 outline-brand transition-colors peer-checked:border-zinc-900 peer-focus-visible:outline-2 hover:border-zinc-400 dark:border-zinc-700 dark:peer-checked:border-zinc-100 dark:hover:border-zinc-500"
                    v-html="thumbnails[choice.key]"
                />
                <div
                    class="mt-1.5 text-center text-xs text-zinc-600 peer-checked:font-semibold peer-checked:text-zinc-900 dark:text-zinc-400 dark:peer-checked:text-zinc-100"
                >
                    {{ choice.label }}
                </div>
            </label>
        </div>
        <FieldError :message="error" />
    </Field>
</template>
