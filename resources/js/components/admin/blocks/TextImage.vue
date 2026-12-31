<script setup lang="ts">
import { ColorPicker, Radio, RadioGroup, Select, SelectOption, Switch } from '@/components/ui';
import BlockMedia from './BlockMedia.vue';
import BlockCta, { type Cta } from './BlockCta.vue';
import BlockRichText from './BlockRichText.vue';
import type { BlockFormProps, Translated } from './fields';
import HeadingOptions from './HeadingOptions.vue';

defineProps<
    BlockFormProps & {
        content: {
            heading: Translated;
            body: Translated;
            hasBackground: boolean;
            reverseLayout: boolean;
            bg: string | null;
            textColor: string | null;
            columnSplit: string;
            imageRatio: string;
            imageRadius: string;
            ctaPrimary: Cta;
            ctaSecondary: Cta;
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
            field="body"
            label="Text"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />

        <BlockMedia :target="content" field="image" label="Image" :types="['image']" />

        <div class="flex flex-col gap-4">
            <Switch v-model="content.hasBackground" label="Use background color" align="left" />
            <Switch v-model="content.reverseLayout" label="Display image on the right" align="left" />
        </div>

        <div v-if="content.hasBackground" class="grid gap-4 md:grid-cols-2">
            <ColorPicker v-model="content.bg" clearable label="Background color" placeholder="Theme" />
            <ColorPicker v-model="content.textColor" clearable label="Text color" placeholder="Theme" />
        </div>

        <RadioGroup v-model="content.columnSplit" variant="segmented" label="Column split">
            <Radio value="even" label="Even" />
            <Radio value="text-wide" label="Wider text" />
            <Radio value="image-wide" label="Wider image" />
        </RadioGroup>

        <div class="grid gap-4 md:grid-cols-2">
            <Select v-model="content.imageRatio" variant="listbox" label="Image shape">
                <SelectOption value="auto" label="Its own" />
                <SelectOption value="1:1" label="Square" />
                <SelectOption value="4:3" label="4:3" />
                <SelectOption value="3:2" label="3:2" />
                <SelectOption value="16:9" label="16:9" />
                <SelectOption value="3:4" label="Portrait" />
            </Select>
            <Select v-model="content.imageRadius" variant="listbox" label="Image corners">
                <SelectOption value="default" label="Default" />
                <SelectOption value="none" label="Square" />
                <SelectOption value="small" label="Small" />
                <SelectOption value="large" label="Large" />
                <SelectOption value="full" label="Round" />
            </Select>
        </div>

        <BlockCta
            :cta="content.ctaPrimary"
            label="Show primary button"
            :locale="locale"
            :multi-locale="multiLocale"
            :options="options"
            @switch-locale="$emit('switchLocale')"
        />
        <BlockCta
            :cta="content.ctaSecondary"
            label="Show secondary button"
            :locale="locale"
            :multi-locale="multiLocale"
            :options="options"
            @switch-locale="$emit('switchLocale')"
        />

        <HeadingOptions :target="content" />
    </div>
</template>
