<script setup lang="ts">
import { ColorPicker, Input, Radio, RadioGroup, Select, SelectOption, Switch } from '@/components/ui';
import { photoCrops } from '@/lib/media';
import BlockMedia from './BlockMedia.vue';
import BlockCta, { type Cta } from './BlockCta.vue';
import BlockRichText from './BlockRichText.vue';
import type { BlockFormProps, Translated } from './fields';
import HeadingLevel from './HeadingLevel.vue';
import MoreOptions from './MoreOptions.vue';

const props = defineProps<
    BlockFormProps & {
        content: {
            heading: Translated;
            subheading: Translated;
            headingColor: string | null;
            subheadingColor: string | null;
            background: {
                type: string;
                gradient: { start: string | null; end: string | null; direction: string };
            };
            align: string;
            verticalAlign: string;
            width: string;
            height: string;
            customHeight: number | string | null;
            headingSize: number | string | null;
            subheadingSize: number | string | null;
            dimSubheading: boolean;
            flush: boolean;
            ctaPrimary: Cta;
            ctaSecondary: Cta;
        };
    }
>();

defineEmits<{ switchLocale: [] }>();

const { headingColor, subheadingColor, headingSize, subheadingSize, dimSubheading, flush } = props.content;
const customized =
    Boolean(headingColor || subheadingColor || headingSize || subheadingSize) || !dimSubheading || !flush;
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
            field="subheading"
            label="Subheading"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />

        <RadioGroup v-model="content.background.type" label="Background" variant="segmented">
            <Radio value="image" label="Image" icon="photo" />
            <Radio value="video" label="Video" icon="video-camera" />
            <Radio value="color" label="Color" icon="swatch" />
        </RadioGroup>

        <BlockMedia
            v-if="content.background.type === 'image'"
            :target="content.background"
            field="image"
            label="Background image"
            :types="['image']"
            :crops="photoCrops"
        />
        <BlockMedia
            v-if="content.background.type === 'video'"
            :target="content.background"
            field="video"
            label="Background video"
            :types="['video']"
        />

        <div v-if="content.background.type === 'color'" class="flex flex-col gap-4">
            <div class="grid gap-4 sm:grid-cols-2">
                <ColorPicker
                    v-model="content.background.gradient.start"
                    clearable
                    label="Start color"
                    :placeholder="options.header_bg"
                />
                <ColorPicker
                    v-model="content.background.gradient.end"
                    clearable
                    label="End color"
                    :placeholder="options.header_bg"
                />
            </div>
            <RadioGroup v-model="content.background.gradient.direction" label="Gradient direction" variant="segmented">
                <Radio value="to-r" label="Left to right" icon="arrow-right" />
                <Radio value="to-b" label="Top to bottom" icon="arrow-down" />
            </RadioGroup>
        </div>

        <div class="grid gap-4 2xl:grid-cols-2">
            <RadioGroup v-model="content.align" label="Text alignment" variant="segmented">
                <Radio value="left" icon="bars-3-bottom-left" label="Left" />
                <Radio value="center" icon="bars-3" label="Center" />
                <Radio value="right" icon="bars-3-bottom-right" label="Right" />
            </RadioGroup>
            <RadioGroup v-model="content.verticalAlign" label="Vertical alignment" variant="segmented">
                <Radio value="top" icon="arrow-up" label="Top" />
                <Radio value="center" icon="minus" label="Center" />
                <Radio value="bottom" icon="arrow-down" label="Bottom" />
            </RadioGroup>
        </div>

        <div class="grid gap-4 sm:grid-cols-2">
            <Select v-model="content.width" variant="listbox" label="Width">
                <SelectOption value="full" label="Full width" />
                <SelectOption value="container" label="Container" />
            </Select>
            <Select v-model="content.height" variant="listbox" label="Height">
                <SelectOption value="auto" label="Fit content" />
                <SelectOption value="large" label="Large" />
                <SelectOption value="screen" label="Full screen" />
                <SelectOption value="custom" label="Exact height" />
            </Select>
        </div>

        <Input
            v-if="content.height === 'custom'"
            v-model="content.customHeight"
            type="number"
            min="120"
            max="2000"
            label="Height in pixels"
        />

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

        <MoreOptions :used="customized">
            <HeadingLevel :target="content" />

            <div class="grid gap-4 sm:grid-cols-2">
                <ColorPicker v-model="content.headingColor" clearable label="Heading color" placeholder="Header text" />
                <ColorPicker
                    v-model="content.subheadingColor"
                    clearable
                    label="Subheading color"
                    placeholder="Header text"
                />
            </div>

            <div class="grid gap-4 sm:grid-cols-2">
                <Input
                    v-model="content.headingSize"
                    type="number"
                    min="12"
                    max="160"
                    label="Heading size in pixels"
                    description="Empty follows the theme."
                />
                <Input
                    v-model="content.subheadingSize"
                    type="number"
                    min="10"
                    max="96"
                    label="Subheading size in pixels"
                    description="Empty follows the theme."
                />
            </div>

            <Switch v-model="content.dimSubheading" label="Fade the subheading" align="left" />
            <Switch
                v-if="(content.width ?? 'full') !== 'container'"
                v-model="content.flush"
                label="No space below the hero"
                align="left"
            />
        </MoreOptions>
    </div>
</template>
