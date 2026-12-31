<script setup lang="ts">
import { computed } from 'vue';
import {
    Callout,
    ColorPicker,
    Input,
    Pillbox,
    PillboxOption,
    Radio,
    RadioGroup,
    Select,
    SelectOption,
    Switch,
    Text,
} from '@/components/ui';
import RecordSelector from '@/components/admin/RecordSelector.vue';
import BlockColumns from './BlockColumns.vue';
import BlockCta, { type Cta } from './BlockCta.vue';
import BlockRichText from './BlockRichText.vue';
import type { BlockFormProps, Translated } from './fields';
import HeadingOptions from './HeadingOptions.vue';

const props = defineProps<
    BlockFormProps & {
        content: {
            heading: Translated;
            recordTypeId: number | string | null;
            source: string;
            recordIds: string[];
            limit: number | string | null;
            categoryId: number | string | null;
            layout: string;
            columns: number | string;
            pagination: string;
            perPage: number | string | null;
            fields: string[];
            fieldPosition: string;
            showImage: boolean;
            dimText: boolean;
            hasBackground: boolean;
            imageShape: string;
            imageFit: string;
            cardBg: string | null;
            cardText: string | null;
            button: Cta;
        };
    }
>();

defineEmits<{ switchLocale: [] }>();

const recordTypes = computed(() => props.options.record_types.filter((type) => !type.admin_only));

const numeric = (key: 'recordTypeId' | 'categoryId') =>
    computed({
        get: () => (props.content[key] === null || props.content[key] === '' ? null : Number(props.content[key])),
        set: (value) => {
            props.content[key] = value === null || value === undefined ? null : Number(value);
        },
    });

const recordTypeId = numeric('recordTypeId');
const categoryId = numeric('categoryId');

const selectedType = computed(() => props.options.record_types.find((type) => type.id === recordTypeId.value));

const recordIds = computed({
    get: () => (Array.isArray(props.content.recordIds) ? props.content.recordIds.map(String) : []),
    set: (value: string[]) => {
        props.content.recordIds = value;
    },
});

const fields = computed({
    get: () => (Array.isArray(props.content.fields) ? props.content.fields : []),
    set: (value) => {
        props.content.fields = value.map(String);
    },
});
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

        <Select v-model="recordTypeId" variant="listbox" label="Content type" placeholder="Choose a content type…">
            <SelectOption v-for="type in recordTypes" :key="type.id" :value="type.id" :label="type.name" />
        </Select>

        <RadioGroup v-model="content.source" variant="segmented" label="Show">
            <Radio value="latest" label="Latest" />
            <Radio value="category" label="By category" />
            <Radio value="manual" label="Hand-picked" />
            <Radio value="related" label="Related" />
        </RadioGroup>

        <Callout
            v-if="content.source === 'related'"
            variant="secondary"
            icon="information-circle"
            text="Shows records sharing a category with the record this block sits on, newest first, leaving that record out. On a page it shows nothing. Leave the content type empty to stay with the record's own type."
        />

        <div v-if="content.source !== 'manual'" class="grid gap-4 md:grid-cols-2">
            <Select
                v-if="content.source === 'category'"
                v-model="categoryId"
                variant="listbox"
                searchable
                label="Category"
                placeholder="Choose a category…"
            >
                <SelectOption
                    v-for="category in options.categories"
                    :key="category.id"
                    :value="category.id"
                    :label="category.name"
                />
            </Select>
            <Input v-model="content.limit" type="number" min="1" max="100" label="Maximum records" />
        </div>

        <RecordSelector
            v-if="content.source === 'manual'"
            v-model="recordIds"
            :record-type-id="recordTypeId"
            label="Records"
        />

        <div class="grid gap-4 md:grid-cols-2">
            <RadioGroup v-model="content.layout" variant="segmented" label="Layout">
                <Radio value="grid" icon="squares-2x2" label="Grid" />
                <Radio value="list" icon="list-bullet" label="List" />
                <Radio value="carousel" icon="view-columns" label="Carousel" />
            </RadioGroup>
            <BlockColumns v-if="content.layout === 'grid'" :target="content" :choices="[2, 3, 4]" />
        </div>

        <div v-if="['grid', 'list'].includes(content.layout)" class="grid gap-4 md:grid-cols-2">
            <Select v-model="content.pagination" variant="listbox" label="Pagination">
                <SelectOption value="none" label="None" />
                <SelectOption value="paged" label="Navigation" />
                <SelectOption value="infinite" label="Infinite scrolling" />
            </Select>
            <Input
                v-if="content.pagination && content.pagination !== 'none'"
                v-model="content.perPage"
                type="number"
                min="1"
                max="48"
                label="Per page"
            />
        </div>

        <template v-if="selectedType && selectedType.fields.length > 0">
            <Pillbox
                v-model="fields"
                label="Extra fields to show"
                placeholder="Choose fields to display below the description…"
            >
                <PillboxOption
                    v-for="field in selectedType.fields"
                    :key="field.key"
                    :value="field.key"
                    :label="field.label"
                />
            </Pillbox>
            <RadioGroup v-model="content.fieldPosition" variant="segmented" label="Where those fields sit">
                <Radio value="footer" label="At the bottom" />
                <Radio value="under-title" label="Under the title" />
            </RadioGroup>
        </template>

        <div class="flex flex-col gap-4">
            <Switch v-model="content.showImage" label="Show each record's image" align="left" />
            <Switch v-model="content.dimText" label="Dim the description" align="left" />
            <Switch v-model="content.hasBackground" label="Use background color" align="left" />
        </div>

        <div v-if="content.showImage" class="grid gap-4 md:grid-cols-2">
            <RadioGroup
                v-if="content.layout !== 'list'"
                v-model="content.imageShape"
                variant="segmented"
                label="Image shape"
            >
                <Radio value="landscape" label="Landscape" />
                <Radio value="square" label="Square" />
                <Radio value="portrait" label="Portrait" />
            </RadioGroup>
            <RadioGroup v-model="content.imageFit" variant="segmented" label="Image fit">
                <Radio value="cover" label="Crop to fill" />
                <Radio value="contain" label="Whole image" />
            </RadioGroup>
        </div>

        <div v-if="content.layout !== 'list'" class="grid gap-4 md:grid-cols-2">
            <ColorPicker v-model="content.cardBg" clearable label="Card background" placeholder="Transparent" />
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
