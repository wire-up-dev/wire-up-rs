<script setup lang="ts">
import { ColorPicker, Input, Select, SelectOption, Switch } from '@/components/ui';
import BlockText from './BlockText.vue';
import type { BlockOptions, Translated } from './fields';

export type Cta = {
    enabled: boolean;
    text: Translated;
    link: { type: string; value: string | number | null; newTab: boolean };
    bg?: string | null;
    textColor?: string | null;
};

const props = withDefaults(
    defineProps<{
        cta: Cta;
        label: string;
        locale: string;
        multiLocale: boolean;
        options: BlockOptions;
        colors?: boolean;
    }>(),
    { colors: true },
);

defineEmits<{ switchLocale: [] }>();

function changeLinkType(type: unknown): void {
    const next = String(type ?? 'page');

    if (next !== props.cta.link.type) {
        props.cta.link.type = next;
        props.cta.link.value = '';
    }
}
</script>

<template>
    <Switch v-model="cta.enabled" :label="label" align="left" />

    <div v-if="cta.enabled" class="grid gap-4 md:grid-cols-2">
        <BlockText
            :target="cta"
            field="text"
            label="Button text"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />
        <Select :model-value="cta.link.type" variant="listbox" label="Link to" @update:model-value="changeLinkType">
            <SelectOption value="page" label="A page" />
            <SelectOption value="url" label="External URL" />
            <SelectOption value="anchor" label="Section on this page" />
        </Select>
        <div class="md:col-span-2">
            <Select
                v-if="cta.link.type === 'page'"
                :model-value="String(cta.link.value ?? '')"
                variant="listbox"
                searchable
                placeholder="Choose a page"
                label="Page"
                @update:model-value="(value) => (cta.link.value = value === null ? '' : String(value))"
            >
                <SelectOption v-for="page in options.pages" :key="page.value" :value="page.value" :label="page.label" />
            </Select>
            <Input
                v-else-if="cta.link.type === 'anchor'"
                v-model="cta.link.value"
                label="Section anchor"
                placeholder="#contact"
            />
            <div v-else class="flex flex-col gap-3">
                <Input v-model="cta.link.value" label="URL" openable />
                <Switch v-model="cta.link.newTab" label="Open in a new tab" align="left" />
            </div>
        </div>
        <template v-if="colors">
            <ColorPicker v-model="cta.bg" clearable label="Button color" placeholder="Theme" />
            <ColorPicker v-model="cta.textColor" clearable label="Text color" placeholder="Theme" />
        </template>
    </div>
</template>
