<script setup lang="ts">
import { Separator, Switch } from '@/components/ui';
import BlockColumns from './BlockColumns.vue';
import BlockCta, { type Cta } from './BlockCta.vue';
import BlockItems from './BlockItems.vue';
import BlockRichText from './BlockRichText.vue';
import BlockText from './BlockText.vue';
import { translatedText, type BlockFormProps, type Translated } from './fields';
import HeadingOptions from './HeadingOptions.vue';

type Item = {
    id?: string;
    name: Translated;
    price: Translated;
    period: Translated;
    description: Translated;
    features: Translated;
    featured: boolean;
    badge: Translated;
    cta: Cta;
};

const props = defineProps<
    BlockFormProps & {
        content: {
            heading: Translated;
            intro: Translated;
            items: Item[];
            columns: number | string;
            hasBackground: boolean;
        };
    }
>();

defineEmits<{ switchLocale: [] }>();

const title = (item: Item) => translatedText(item.name, props.locale).replace(/\s+/g, ' ').trim().slice(0, 50);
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

        <BlockItems v-model="content.items" label="Plans" noun="Plan" :block-type="blockType" :title="title">
            <template #default="{ item }">
                <BlockText
                    :target="item"
                    field="name"
                    label="Plan name"
                    :locale="locale"
                    :multi-locale="multiLocale"
                    @switch-locale="$emit('switchLocale')"
                />
                <div class="grid gap-4 md:grid-cols-2">
                    <BlockText
                        :target="item"
                        field="price"
                        label="Price"
                        :locale="locale"
                        :multi-locale="multiLocale"
                        @switch-locale="$emit('switchLocale')"
                    />
                    <BlockText
                        :target="item"
                        field="period"
                        label="Period"
                        :locale="locale"
                        :multi-locale="multiLocale"
                        @switch-locale="$emit('switchLocale')"
                    />
                </div>
                <BlockText
                    :target="item"
                    field="description"
                    label="Short description"
                    :locale="locale"
                    :multi-locale="multiLocale"
                    @switch-locale="$emit('switchLocale')"
                />
                <BlockRichText
                    :target="item"
                    field="features"
                    label="Features"
                    :locale="locale"
                    :multi-locale="multiLocale"
                    @switch-locale="$emit('switchLocale')"
                />
                <Switch v-model="item.featured" label="Highlight this plan" align="left" />
                <BlockText
                    v-if="item.featured"
                    :target="item"
                    field="badge"
                    label="Highlight label"
                    :locale="locale"
                    :multi-locale="multiLocale"
                    @switch-locale="$emit('switchLocale')"
                />
                <Separator />
                <BlockCta
                    :cta="item.cta"
                    label="Show a button"
                    :locale="locale"
                    :multi-locale="multiLocale"
                    :options="options"
                    @switch-locale="$emit('switchLocale')"
                />
            </template>
        </BlockItems>

        <BlockColumns :target="content" :choices="[2, 3, 4]" />

        <Switch v-model="content.hasBackground" label="Use background color" align="left" />

        <HeadingOptions :target="content" />
    </div>
</template>
