<script setup lang="ts">
import { ColorPicker, Select, SelectOption, Switch } from '@/components/ui';
import { squareCrops } from '@/lib/media';
import BlockMedia from './BlockMedia.vue';
import BlockColumns from './BlockColumns.vue';
import BlockItems from './BlockItems.vue';
import BlockRichText from './BlockRichText.vue';
import BlockText from './BlockText.vue';
import { translatedText, type BlockFormProps, type Translated } from './fields';
import HeadingOptions from './HeadingOptions.vue';

type Item = { id?: string; quote: Translated; author: Translated; role: Translated; rating: number | string | null };

const props = defineProps<
    BlockFormProps & {
        content: {
            heading: Translated;
            intro: Translated;
            items: Item[];
            layout: string;
            columns: number | string;
            hasBackground: boolean;
            amberStars: boolean;
            cardBg: string | null;
            cardText: string | null;
        };
    }
>();

defineEmits<{ switchLocale: [] }>();

const title = (item: Item) => translatedText(item.author, props.locale).replace(/\s+/g, ' ').trim().slice(0, 50);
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
            label="Testimonials"
            noun="Testimonial"
            :block-type="blockType"
            :title="title"
        >
            <template #default="{ item }">
                <BlockRichText
                    :target="item"
                    field="quote"
                    label="Quote"
                    :locale="locale"
                    :multi-locale="multiLocale"
                    @switch-locale="$emit('switchLocale')"
                />
                <div class="grid gap-4 md:grid-cols-2">
                    <BlockText
                        :target="item"
                        field="author"
                        label="Author"
                        :locale="locale"
                        :multi-locale="multiLocale"
                        @switch-locale="$emit('switchLocale')"
                    />
                    <BlockText
                        :target="item"
                        field="role"
                        label="Role / company"
                        :locale="locale"
                        :multi-locale="multiLocale"
                        @switch-locale="$emit('switchLocale')"
                    />
                </div>
                <BlockMedia :target="item" field="avatar" label="Avatar" :types="['image']" :crops="squareCrops" />
                <Select
                    :model-value="Number(item.rating ?? 0)"
                    variant="listbox"
                    label="Rating"
                    @update:model-value="(value) => (item.rating = Number(value ?? 0))"
                >
                    <SelectOption :value="0" label="No rating" />
                    <SelectOption
                        v-for="star in 5"
                        :key="star"
                        :value="star"
                        :label="star === 1 ? '1 star' : `${star} stars`"
                    />
                </Select>
            </template>
        </BlockItems>

        <div class="grid gap-4 md:grid-cols-2">
            <Select v-model="content.layout" variant="listbox" label="Layout">
                <SelectOption value="grid" label="Grid" />
                <SelectOption value="carousel" label="Carousel" />
                <SelectOption value="single" label="Single (featured)" />
                <SelectOption value="split" label="Split" />
            </Select>
            <BlockColumns
                v-if="content.layout === 'grid'"
                :target="content"
                :choices="[2, 3]"
                :labels="{ 2: 'Two', 3: 'Three' }"
            />
        </div>

        <div class="flex flex-col gap-4">
            <Switch v-model="content.hasBackground" label="Use background color" align="left" />
            <Switch v-model="content.amberStars" label="Use gold star ratings" align="left" />
        </div>

        <div class="grid gap-4 md:grid-cols-2">
            <ColorPicker v-model="content.cardBg" clearable label="Card background" placeholder="Theme" />
            <ColorPicker v-model="content.cardText" clearable label="Card text" placeholder="Theme" />
        </div>

        <HeadingOptions :target="content" />
    </div>
</template>
