<script setup lang="ts">
import { Input, Select, SelectOption, Switch } from '@/components/ui';
import BlockMedia from './BlockMedia.vue';
import BlockColumns from './BlockColumns.vue';
import BlockItems from './BlockItems.vue';
import BlockRichText from './BlockRichText.vue';
import BlockText from './BlockText.vue';
import { translatedText, type BlockFormProps, type Translated } from './fields';
import HeadingOptions from './HeadingOptions.vue';

type Item = { id?: string; name: Translated; link: string | null; tier: string | null };

const props = defineProps<
    BlockFormProps & {
        content: {
            heading: Translated;
            intro: Translated;
            items: Item[];
            layout: string;
            columns: number | string;
            hasBackground: boolean;
            showNames: boolean;
            grayscale: boolean;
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

        <BlockItems v-model="content.items" label="Sponsors" noun="Sponsor" :block-type="blockType" :title="title">
            <template #default="{ item }">
                <BlockMedia :target="item" field="logo" label="Logo" :types="['image']" />
                <BlockText
                    :target="item"
                    field="name"
                    label="Name"
                    :locale="locale"
                    :multi-locale="multiLocale"
                    @switch-locale="$emit('switchLocale')"
                />
                <div class="grid gap-4 md:grid-cols-2">
                    <Input
                        :model-value="item.link"
                        label="Link"
                        openable
                        @update:model-value="(value) => (item.link = value === null ? null : String(value))"
                    />
                    <Input
                        :model-value="item.tier"
                        label="Tier"
                        placeholder="e.g. Gold"
                        @update:model-value="(value) => (item.tier = value === null ? null : String(value))"
                    />
                </div>
            </template>
        </BlockItems>

        <div class="grid gap-4 md:grid-cols-2">
            <Select v-model="content.layout" variant="listbox" label="Layout">
                <SelectOption value="grid" label="Grid" />
                <SelectOption value="marquee" label="Marquee" />
                <SelectOption value="grouped" label="Grouped by tier" />
            </Select>

            <BlockColumns v-if="content.layout === 'grid'" :target="content" :choices="[3, 4, 5, 6]" />
        </div>

        <div class="flex flex-col gap-4">
            <Switch v-model="content.hasBackground" label="Use background color" align="left" />
            <Switch v-model="content.showNames" label="Show sponsor names" align="left" />
            <Switch v-model="content.grayscale" label="Show logos in grayscale (color on hover)" align="left" />
        </div>

        <HeadingOptions :target="content" />
    </div>
</template>
