<script setup lang="ts">
import { Input, Radio, RadioGroup, Select, SelectOption, Switch } from '@/components/ui';
import BlockItems from './BlockItems.vue';
import BlockText from './BlockText.vue';
import { translatedText, type BlockFormProps, type Translated } from './fields';

type Item = {
    id?: string;
    text: Translated;
    variant: string;
    link: { type: string; value: string | number | null; newTab: boolean };
};

const props = defineProps<BlockFormProps & { content: { items: Item[]; align: string; hasBackground: boolean } }>();

defineEmits<{ switchLocale: [] }>();

const title = (item: Item) => translatedText(item.text, props.locale).replace(/\s+/g, ' ').trim().slice(0, 50);
</script>

<template>
    <div class="flex flex-col gap-6">
        <BlockItems
            v-model="content.items"
            label="Buttons"
            noun="Button"
            :block-type="blockType"
            :title="title"
            body-class="grid gap-4 md:grid-cols-2"
        >
            <template #default="{ item }">
                <BlockText
                    :target="item"
                    field="text"
                    label="Button text"
                    :locale="locale"
                    :multi-locale="multiLocale"
                    @switch-locale="$emit('switchLocale')"
                />
                <Select v-model="item.variant" variant="listbox" label="Style">
                    <SelectOption value="primary" label="Primary" />
                    <SelectOption value="secondary" label="Secondary" />
                    <SelectOption value="outline" label="Outline" />
                </Select>
                <Select v-model="item.link.type" variant="listbox" label="Link to">
                    <SelectOption value="page" label="A page" />
                    <SelectOption value="url" label="External URL" />
                    <SelectOption value="anchor" label="Section on this page" />
                </Select>
                <div class="md:col-span-2">
                    <Select
                        v-if="item.link.type === 'page'"
                        :model-value="String(item.link.value ?? '')"
                        variant="listbox"
                        searchable
                        placeholder="Choose a page"
                        label="Page"
                        @update:model-value="(value) => (item.link.value = value === null ? '' : String(value))"
                    >
                        <SelectOption
                            v-for="page in options.pages"
                            :key="page.value"
                            :value="page.value"
                            :label="page.label"
                        />
                    </Select>
                    <Input
                        v-else-if="item.link.type === 'anchor'"
                        v-model="item.link.value"
                        label="Section anchor"
                        placeholder="#contact"
                    />
                    <div v-else class="flex flex-col gap-3">
                        <Input v-model="item.link.value" label="URL" openable />
                        <Switch v-model="item.link.newTab" label="Open in a new tab" align="left" />
                    </div>
                </div>
            </template>
        </BlockItems>

        <RadioGroup v-model="content.align" label="Alignment" variant="segmented">
            <Radio value="left" icon="bars-3-bottom-left" label="Left" />
            <Radio value="center" icon="bars-3" label="Center" />
            <Radio value="right" icon="bars-3-bottom-right" label="Right" />
        </RadioGroup>

        <Switch v-model="content.hasBackground" label="Use background color" align="left" />
    </div>
</template>
