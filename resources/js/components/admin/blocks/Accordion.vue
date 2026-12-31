<script setup lang="ts">
import { Radio, RadioGroup, Switch } from '@/components/ui';
import BlockItems from './BlockItems.vue';
import BlockRichText from './BlockRichText.vue';
import BlockText from './BlockText.vue';
import { plainTitle, translatedText, type BlockFormProps, type Translated } from './fields';
import HeadingOptions from './HeadingOptions.vue';

type Item = { id?: string; title: Translated; body: Translated };

const props = defineProps<
    BlockFormProps & {
        content: { heading: Translated; items: Item[]; icon: string; exclusive: boolean; hasBackground: boolean };
    }
>();

defineEmits<{ switchLocale: [] }>();

const title = (item: Item) => plainTitle(translatedText(item.title, props.locale));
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

        <BlockItems v-model="content.items" label="Items" noun="Item" :block-type="blockType" :title="title">
            <template #default="{ item }">
                <BlockText
                    :target="item"
                    field="title"
                    label="Title"
                    :locale="locale"
                    :multi-locale="multiLocale"
                    @switch-locale="$emit('switchLocale')"
                />
                <BlockRichText
                    :target="item"
                    field="body"
                    label="Content"
                    :locale="locale"
                    :multi-locale="multiLocale"
                    @switch-locale="$emit('switchLocale')"
                />
            </template>
        </BlockItems>

        <RadioGroup v-model="content.icon" variant="segmented" label="Indicator">
            <Radio value="chevron" label="Chevron" />
            <Radio value="plus-minus" label="Plus / minus" />
        </RadioGroup>

        <div class="flex flex-col gap-4">
            <Switch v-model="content.exclusive" label="Only one item open at a time" align="left" />
            <Switch v-model="content.hasBackground" label="Use background color" align="left" />
        </div>

        <HeadingOptions :target="content" />
    </div>
</template>
