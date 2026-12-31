<script setup lang="ts">
import { computed } from 'vue';
import { Input, Label, Pillbox, PillboxOption, Radio, RadioGroup, Switch } from '@/components/ui';
import BlockColumns from './BlockColumns.vue';
import BlockRichText from './BlockRichText.vue';
import BlockText from './BlockText.vue';
import type { BlockFormProps, Translated } from './fields';
import HeadingOptions from './HeadingOptions.vue';

const props = defineProps<
    BlockFormProps & {
        content: {
            heading: Translated;
            sources: (string | number)[];
            labels: Record<string, Translated> | unknown[];
            layout: string;
            columns: number | string;
            placeholder: Translated;
            perType: number | string;
            showImage: boolean;
            imageShape: string;
            imageFit: string;
            hasBackground: boolean;
        };
    }
>();

defineEmits<{ switchLocale: [] }>();

const sourceNames = computed(
    () =>
        new Map<string, string>([
            ...props.options.record_types.map((type): [string, string] => [String(type.id), type.name]),
            ['pages', 'Pages'],
        ]),
);

const sources = computed({
    get: () => (Array.isArray(props.content.sources) ? props.content.sources.map(String) : []),
    set: (value) => {
        props.content.sources = value.map(String);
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

        <Pillbox v-model="sources" label="Content types to search" placeholder="Choose what visitors can search…">
            <PillboxOption v-for="[value, name] in sourceNames" :key="value" :value="value" :label="name" />
        </Pillbox>

        <div v-if="sources.some((source) => sourceNames.has(source))" class="flex flex-col gap-4">
            <Label>Labels shown on the site</Label>
            <div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
                <template v-for="source in sources" :key="source">
                    <BlockText
                        v-if="sourceNames.has(source)"
                        :target="content"
                        :field="`labels.${source}`"
                        :label="sourceNames.get(source) ?? source"
                        :locale="locale"
                        :multi-locale="multiLocale"
                        @switch-locale="$emit('switchLocale')"
                    />
                </template>
            </div>
        </div>

        <div class="grid gap-4 md:grid-cols-2">
            <RadioGroup v-model="content.layout" variant="segmented" label="Layout">
                <Radio value="grid" icon="squares-2x2" label="Grid" />
                <Radio value="list" icon="list-bullet" label="List" />
            </RadioGroup>

            <BlockColumns v-if="content.layout === 'grid'" :target="content" :choices="[2, 3, 4]" />
        </div>

        <BlockText
            :target="content"
            field="placeholder"
            label="Search box placeholder"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />

        <Input
            v-model="content.perType"
            type="number"
            min="1"
            max="24"
            label="Results shown per type"
            description="The total match count is always shown; this limits how many cards appear under each type."
        />

        <div class="flex flex-col gap-4">
            <Switch v-model="content.showImage" label="Show each result's image" align="left" />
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

        <HeadingOptions :target="content" />
    </div>
</template>
