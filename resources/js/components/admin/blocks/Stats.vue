<script setup lang="ts">
import { Radio, RadioGroup, Switch } from '@/components/ui';
import BlockColumns from './BlockColumns.vue';
import BlockItems from './BlockItems.vue';
import BlockRichText from './BlockRichText.vue';
import BlockText from './BlockText.vue';
import { translatedText, type BlockFormProps, type Translated } from './fields';
import HeadingOptions from './HeadingOptions.vue';

type Item = { id?: string; label: Translated; value: Translated };

const props = defineProps<
    BlockFormProps & {
        content: {
            heading: Translated;
            intro: Translated;
            items: Item[];
            layout: string;
            columns: number | string;
            hasBackground: boolean;
        };
    }
>();

defineEmits<{ switchLocale: [] }>();

const title = (item: Item) => translatedText(item.label, props.locale).replace(/\s+/g, ' ').trim().slice(0, 50);
</script>

<template>
    <div class="flex flex-col gap-6">
        <BlockRichText
            :target="content"
            field="heading"
            label="Heading"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />
        <BlockRichText
            :target="content"
            field="intro"
            label="Subheading"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />

        <BlockItems
            v-model="content.items"
            label="Stats"
            noun="Stat"
            :block-type="blockType"
            :title="title"
            body-class="grid gap-4 md:grid-cols-2"
        >
            <template #default="{ item }">
                <BlockText
                    :target="item"
                    field="label"
                    label="Label"
                    :locale="locale"
                    :multi-locale="multiLocale"
                    @switch-locale="$emit('switchLocale')"
                />
                <BlockText
                    :target="item"
                    field="value"
                    label="Value"
                    :locale="locale"
                    :multi-locale="multiLocale"
                    @switch-locale="$emit('switchLocale')"
                />
            </template>
        </BlockItems>

        <div class="grid gap-4 md:grid-cols-2">
            <RadioGroup v-model="content.layout" variant="segmented" label="Layout">
                <Radio value="plain" label="Plain" />
                <Radio value="cards" label="Cards" />
                <Radio value="dividers" label="Dividers" />
            </RadioGroup>

            <BlockColumns :target="content" :choices="[2, 3, 4]" />
        </div>

        <Switch v-model="content.hasBackground" label="Use background color" align="left" />

        <HeadingOptions :target="content" />
    </div>
</template>
