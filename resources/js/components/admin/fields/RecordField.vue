<script setup lang="ts">
import { computed } from 'vue';
import DateTimePicker from '@/components/admin/DateTimePicker.vue';
import RecordSelector from '@/components/admin/RecordSelector.vue';
import TranslatedField from '@/components/admin/TranslatedField.vue';
import {
    ColorPicker,
    DatePicker,
    Description,
    Editor,
    FieldError,
    Input,
    Pillbox,
    PillboxOption,
    Select,
    SelectOption,
    Switch,
    Text,
    Textarea,
} from '@/components/ui';
import type { Currency, EditorField, FieldData, FieldScalar, FieldValue } from './types';

const props = defineProps<{
    field: EditorField;
    data: FieldData;
    locale: string;
    multiLocale: boolean;
    errors: Record<string, string>;
    currency: Currency;
    recordId?: number;
}>();

defineEmits<{ switchLocale: [] }>();

const path = computed(() =>
    props.field.translatable ? `data.${props.field.key}.${props.locale}` : `data.${props.field.key}`,
);

const isText = computed(() => props.field.translatable && ['text', 'textarea', 'rich-text'].includes(props.field.type));

const error = computed(() => props.errors[path.value]);

function translations(): Record<string, FieldScalar> {
    const current = props.data[props.field.key];

    if (current !== null && current !== undefined && typeof current === 'object' && !Array.isArray(current)) {
        return current;
    }

    const created: Record<string, FieldScalar> = {};
    props.data[props.field.key] = created;

    return created;
}

const value = computed({
    get: (): FieldValue | undefined =>
        props.field.translatable ? translations()[props.locale] : props.data[props.field.key],
    set: (next: FieldValue) => {
        if (props.field.translatable) {
            translations()[props.locale] =
                Array.isArray(next) || (next !== null && typeof next === 'object') ? null : next;
        } else {
            props.data[props.field.key] = next;
        }
    },
});

const text = computed({
    get: () => (value.value === null || value.value === undefined ? '' : String(value.value)),
    set: (next: string | number | null) => {
        value.value = next === null ? '' : String(next);
    },
});

const flag = computed({
    get: () => value.value === true || value.value === 1 || value.value === '1',
    set: (next: boolean) => {
        value.value = next;
    },
});

const color = computed({
    get: () => (typeof value.value === 'string' && value.value !== '' ? value.value : null),
    set: (next: string | null) => {
        value.value = next;
    },
});

const allowed = computed<string[] | null>(() => {
    if (props.field.type === 'multi-select') {
        return props.field.options;
    }

    return null;
});

const list = computed({
    get: (): string[] => (Array.isArray(value.value) ? value.value.map(String) : []),
    set: (next: (string | number | boolean | null)[]) => {
        const items = next.map((item) => String(item).trim()).filter((item) => item !== '');
        const known = allowed.value;

        value.value = [...new Set(known ? items.filter((item) => known.includes(item)) : items)];
    },
});

const selected = computed({
    get: () => (typeof value.value === 'string' && value.value !== '' ? value.value : null),
    set: (next: unknown) => {
        value.value = typeof next === 'string' ? next : null;
    },
});
</script>

<template>
    <Switch
        v-if="field.type === 'boolean'"
        v-model="flag"
        :label="field.label"
        :description="field.help || undefined"
        align="left"
    />

    <TranslatedField
        v-else
        :label="field.label"
        :badge="field.required ? 'Required' : undefined"
        :locale="locale"
        :multi-locale="multiLocale && field.translatable"
        :error="error"
        :texts="isText ? data[field.key] : undefined"
        @switch-locale="$emit('switchLocale')"
    >
        <Textarea
            v-if="field.type === 'textarea'"
            :key="path"
            v-model="text"
            :rows="4"
            :aria-required="field.required || undefined"
        />

        <Editor v-else-if="field.type === 'rich-text'" :key="path" v-model="text" min-height="min-h-25" />

        <Input
            v-else-if="field.type === 'number'"
            :key="path"
            v-model="text"
            type="number"
            :step="field.minutes ? 5 : 'any'"
            :min="field.minutes ? 5 : undefined"
            :suffix="field.minutes ? 'min' : undefined"
            :aria-required="field.required || undefined"
        />

        <Input
            v-else-if="field.type === 'money'"
            :key="path"
            v-model="text"
            inputmode="decimal"
            :prefix="currency.symbol"
            :aria-required="field.required || undefined"
        />

        <Input
            v-else-if="field.type === 'url'"
            :key="path"
            v-model="text"
            type="url"
            icon="link"
            openable
            :aria-required="field.required || undefined"
        />

        <Input
            v-else-if="field.type === 'email'"
            v-model="text"
            type="email"
            icon="envelope"
            :aria-required="field.required || undefined"
        />

        <ColorPicker v-else-if="field.type === 'color'" v-model="color" clearable />

        <DatePicker
            v-else-if="field.type === 'date'"
            :key="path"
            v-model="selected"
            :aria-label="field.label"
            :clearable="!field.required"
            selectable-header
        />

        <DateTimePicker
            v-else-if="field.type === 'datetime'"
            :key="path"
            v-model="selected"
            :label="field.label"
            :clearable="!field.required"
        />

        <Select
            v-else-if="field.type === 'select'"
            :key="path"
            v-model="selected"
            variant="listbox"
            placeholder="Choose an option"
            clearable
        >
            <SelectOption v-for="option in field.options" :key="option" :value="option">{{ option }}</SelectOption>
        </Select>

        <Pillbox v-else-if="field.type === 'multi-select'" v-model="list" placeholder="Choose options…">
            <PillboxOption v-for="option in field.options" :key="option" :value="option">{{ option }}</PillboxOption>
        </Pillbox>

        <Pillbox
            v-else-if="field.type === 'tags'"
            v-model="list"
            variant="combobox"
            creatable
            placeholder="Type a tag…"
        >
            <PillboxOption v-for="tag in list" :key="tag" :value="tag">{{ tag }}</PillboxOption>
        </Pillbox>

        <template v-else-if="field.type === 'relationship'">
            <RecordSelector
                v-if="field.linkable"
                v-model="list"
                :record-type-id="field.record_type_id"
                :max="field.multiple ? 30 : 1"
                :reorderable="field.multiple"
                :exclude="recordId"
            />
            <Text v-else variant="subtle"
                >Choose which content type this field links to under Settings → Content → Content types.</Text
            >
        </template>

        <Input v-else :key="path" v-model="text" :aria-required="field.required || undefined" />

        <Description v-if="field.help">{{ field.help }}</Description>
    </TranslatedField>
    <FieldError v-if="field.type === 'boolean'" :message="error" />
</template>
