<script setup lang="ts">
import { Input, Radio, RadioGroup, Select, SelectOption, Switch } from '@/components/ui';
import { photoCrops } from '@/lib/media';
import BlockMedia from './BlockMedia.vue';
import BlockRichText from './BlockRichText.vue';
import type { BlockFormProps, Translated } from './fields';
import HeadingOptions from './HeadingOptions.vue';

defineProps<
    BlockFormProps & {
        content: {
            heading: Translated;
            intro: Translated;
            width: string;
            frame: boolean;
            imageLink: { link: { type: string; value: string | number | null; newTab: boolean } };
            hasBackground: boolean;
        };
    }
>();

defineEmits<{ switchLocale: [] }>();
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

        <BlockMedia :target="content" field="image" label="Image" :types="['image']" :crops="photoCrops" />

        <RadioGroup v-model="content.width" variant="segmented" label="Width">
            <Radio value="normal" label="Normal" />
            <Radio value="full" label="Full-bleed" />
        </RadioGroup>

        <Switch
            v-model="content.frame"
            label="Frame the image"
            description="A hairline border and a soft drop shadow, for screenshots and product shots."
            align="left"
        />

        <div class="grid gap-4 md:grid-cols-2">
            <Select v-model="content.imageLink.link.type" variant="listbox" label="Link (optional)">
                <SelectOption value="url" label="External URL" />
                <SelectOption value="page" label="A page" />
                <SelectOption value="anchor" label="Section on this page" />
            </Select>
            <Select
                v-if="content.imageLink.link.type === 'page'"
                :model-value="String(content.imageLink.link.value ?? '')"
                variant="listbox"
                searchable
                placeholder="Choose a page"
                label="Page"
                @update:model-value="(value) => (content.imageLink.link.value = value === null ? '' : String(value))"
            >
                <SelectOption v-for="page in options.pages" :key="page.value" :value="page.value" :label="page.label" />
            </Select>
            <Input
                v-else-if="content.imageLink.link.type === 'anchor'"
                v-model="content.imageLink.link.value"
                label="Section anchor"
                placeholder="#contact"
            />
            <template v-else>
                <Input v-model="content.imageLink.link.value" label="URL" openable />
                <Switch
                    v-model="content.imageLink.link.newTab"
                    class="md:col-span-2"
                    label="Open in a new tab"
                    align="left"
                />
            </template>
        </div>

        <Switch v-model="content.hasBackground" label="Use background color" align="left" />

        <HeadingOptions :target="content" />
    </div>
</template>
