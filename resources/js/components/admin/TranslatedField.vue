<script setup lang="ts">
import { provideField } from '@/lib/field';
import { Badge, Field, FieldError, Label, Text, Tooltip } from '@/components/ui';

const props = defineProps<{
    label: string;
    badge?: string;
    locale: string;
    multiLocale: boolean;
    note?: string;
    error?: string;
}>();

defineEmits<{ switchLocale: [] }>();

const { id, labelId, errorId } = provideField(() => props.error);
</script>

<template>
    <Field>
        <div class="flex items-center gap-3">
            <Label :id="labelId" :for="id" :badge="badge">{{ label }}</Label>
            <Tooltip v-if="multiLocale" content="Change language">
                <Badge
                    as="button"
                    size="sm"
                    inset="top bottom"
                    class="py-0.5! text-xs"
                    @click.prevent="$emit('switchLocale')"
                    >{{ locale.toUpperCase() }}</Badge
                >
            </Tooltip>
            <Text v-if="note" size="sm" class="ml-auto">{{ note }}</Text>
        </div>
        <slot />
        <FieldError :id="errorId" :message="error" />
    </Field>
</template>
