<script setup lang="ts">
import { computed } from 'vue';
import TranslatedField from '@/components/admin/TranslatedField.vue';
import { Editor } from '@/components/ui';
import { fieldText, setFieldText } from './fields';

const props = defineProps<{
    target: Record<string, unknown>;
    field: string;
    label: string;
    locale: string;
    multiLocale: boolean;
    placeholder?: string;
    toolbar?: string;
}>();

defineEmits<{ switchLocale: [] }>();

const value = computed({
    get: () => fieldText(props.target, props.field, props.locale),
    set: (html) => setFieldText(props.target, props.field, props.locale, html),
});
</script>

<template>
    <TranslatedField :label="label" :locale="locale" :multi-locale="multiLocale" @switch-locale="$emit('switchLocale')">
        <Editor
            :key="`${field}-${locale}`"
            v-model="value"
            :placeholder="placeholder"
            :toolbar="toolbar ? `${toolbar} | badge | source` : undefined"
            min-height="min-h-25"
        />
    </TranslatedField>
</template>
