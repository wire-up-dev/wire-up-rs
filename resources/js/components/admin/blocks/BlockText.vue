<script setup lang="ts">
import { computed } from 'vue';
import TranslatedField from '@/components/admin/TranslatedField.vue';
import { Input } from '@/components/ui';
import { fieldText, fieldValue, setFieldText } from './fields';

const props = defineProps<{
    target: Record<string, unknown>;
    field: string;
    label: string;
    locale: string;
    multiLocale: boolean;
    note?: string;
    placeholder?: string;
}>();

defineEmits<{ switchLocale: [] }>();

const value = computed({
    get: () => fieldText(props.target, props.field, props.locale),
    set: (text) => setFieldText(props.target, props.field, props.locale, String(text ?? '')),
});
</script>

<template>
    <TranslatedField
        :label="label"
        :locale="locale"
        :multi-locale="multiLocale"
        :note="note"
        :texts="fieldValue(target, field)"
        @switch-locale="$emit('switchLocale')"
    >
        <Input :key="`${field}-${locale}`" v-model="value" :placeholder="placeholder" />
    </TranslatedField>
</template>
