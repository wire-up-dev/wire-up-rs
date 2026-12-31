<script setup lang="ts">
import { ColorPicker, Icon, Radio, RadioGroup, Select, SelectOption, Switch } from '@/components/ui';
import type { IconName } from '@/components/ui/icons';
import BlockMedia from './BlockMedia.vue';
import BlockColumns from './BlockColumns.vue';
import BlockCta, { type Cta } from './BlockCta.vue';
import BlockItems from './BlockItems.vue';
import BlockRichText from './BlockRichText.vue';
import BlockText from './BlockText.vue';
import { translatedText, type BlockFormProps, type Translated } from './fields';
import HeadingOptions from './HeadingOptions.vue';

type Item = { id?: string; media: string; icon: string | null; title: Translated; body: Translated; cta: Cta };

const props = defineProps<
    BlockFormProps & {
        content: {
            heading: Translated;
            intro: Translated;
            items: Item[];
            layout: string;
            columns: number | string;
            imageHeight: string;
            imageShape: string;
            imageFit: string;
            imageRounded: boolean;
            linkCards: boolean;
            hasBackground: boolean;
            cardStyle: boolean;
            cardBg: string | null;
            cardText: string | null;
            button: Cta;
        };
    }
>();

defineEmits<{ switchLocale: [] }>();

const title = (item: Item) => translatedText(item.title, props.locale).replace(/\s+/g, ' ').trim().slice(0, 50);

const iconLabel = (name: string) => {
    const words = name.replace(/-/g, ' ');

    return words.charAt(0).toUpperCase() + words.slice(1);
};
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

        <BlockItems v-model="content.items" label="Cards" noun="Card" :block-type="blockType" :title="title">
            <template #default="{ item }">
                <RadioGroup v-model="item.media" variant="segmented" label="Show">
                    <Radio value="image" label="Image" />
                    <Radio value="icon" label="Icon" />
                </RadioGroup>
                <BlockMedia
                    v-if="item.media === 'image'"
                    :target="item"
                    field="image"
                    label="Image"
                    :types="['image']"
                />
                <Select
                    v-if="item.media === 'icon'"
                    v-model="item.icon"
                    variant="listbox"
                    searchable
                    clearable
                    placeholder="Choose an icon"
                    label="Icon"
                >
                    <SelectOption v-for="icon in options.icons" :key="icon" :value="icon" :label="iconLabel(icon)">
                        <span class="flex items-center gap-2">
                            <Icon :name="icon as IconName" variant="mini" class="size-4 shrink-0" />
                            {{ iconLabel(icon) }}
                        </span>
                    </SelectOption>
                </Select>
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
                    label="Description"
                    :locale="locale"
                    :multi-locale="multiLocale"
                    @switch-locale="$emit('switchLocale')"
                />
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

        <div class="grid gap-4 md:grid-cols-2">
            <RadioGroup v-model="content.layout" variant="segmented" label="Layout">
                <Radio value="grid" icon="squares-2x2" label="Grid" />
                <Radio value="list" icon="list-bullet" label="List" />
                <Radio value="carousel" icon="view-columns" label="Carousel" />
            </RadioGroup>
            <BlockColumns v-if="(content.layout ?? 'grid') === 'grid'" :target="content" :choices="[2, 3, 4]" />
            <Select v-model="content.imageHeight" variant="listbox" label="Image height">
                <SelectOption value="icon" label="Icon" />
                <SelectOption value="small" label="Small" />
                <SelectOption value="medium" label="Medium" />
                <SelectOption value="large" label="Large" />
                <SelectOption value="xl" label="Extra large" />
            </Select>
            <Select v-model="content.imageShape" variant="listbox" label="Image shape">
                <SelectOption value="natural" label="As uploaded" />
                <SelectOption value="landscape" label="Landscape" />
                <SelectOption value="portrait" label="Portrait" />
            </Select>
            <RadioGroup
                v-if="(content.imageShape ?? 'natural') !== 'natural'"
                v-model="content.imageFit"
                variant="segmented"
                label="Image fit"
            >
                <Radio value="cover" label="Crop to fill" />
                <Radio value="contain" label="Whole image" />
            </RadioGroup>
        </div>

        <div class="flex flex-col gap-4">
            <Switch v-model="content.imageRounded" label="Round the image corners" align="left" />
            <Switch
                v-model="content.linkCards"
                label="Make the whole card clickable"
                description="Uses each card's button link."
                align="left"
            />
            <Switch v-model="content.hasBackground" label="Use background color" align="left" />
            <Switch v-model="content.cardStyle" label="Show cards with a background" align="left" />
        </div>

        <div v-if="content.cardStyle" class="grid gap-4 md:grid-cols-2">
            <ColorPicker v-model="content.cardBg" clearable label="Card background" placeholder="Theme" />
            <ColorPicker v-model="content.cardText" clearable label="Card text" placeholder="Theme" />
        </div>

        <BlockCta
            :cta="content.button"
            label="Show a “view more” button"
            :colors="false"
            :locale="locale"
            :multi-locale="multiLocale"
            :options="options"
            @switch-locale="$emit('switchLocale')"
        />

        <HeadingOptions :target="content" />
    </div>
</template>
