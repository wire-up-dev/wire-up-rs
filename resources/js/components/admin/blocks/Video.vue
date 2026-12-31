<script setup lang="ts">
import { Input, Radio, RadioGroup, Switch, Text } from '@/components/ui';
import BlockMedia from './BlockMedia.vue';
import BlockRichText from './BlockRichText.vue';
import type { BlockFormProps, Translated } from './fields';
import HeadingOptions from './HeadingOptions.vue';

defineProps<
    BlockFormProps & {
        content: {
            heading: Translated;
            intro: Translated;
            source: string;
            url: string | null;
            aspect: string;
            customAspect: string | null;
            autoplay: boolean;
            loop: boolean;
            muted: boolean;
            controls: boolean;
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

        <RadioGroup v-model="content.source" variant="segmented" label="Video source">
            <Radio value="upload" icon="arrow-up-tray" label="Uploaded" />
            <Radio value="url" icon="link" label="Link / embed" />
        </RadioGroup>

        <BlockMedia
            v-if="content.source === 'upload'"
            :target="content"
            field="video"
            label="Video"
            :types="['video']"
        />

        <Input
            v-if="content.source === 'url'"
            v-model="content.url"
            label="Video URL"
            :placeholder="'https://www.youtube.com/watch?v=...'"
            description="A YouTube or Vimeo link, or a direct .mp4 / .webm URL."
            openable
        />

        <BlockMedia :target="content" field="poster" label="Poster image" :types="['image']" />

        <RadioGroup v-model="content.aspect" variant="segmented" label="Aspect ratio">
            <Radio value="16:9" label="16:9" />
            <Radio value="9:16" label="9:16" />
            <Radio value="4:3" label="4:3" />
            <Radio value="auto" label="Auto" />
            <Radio value="custom" label="Custom" />
        </RadioGroup>

        <Text v-if="content.aspect === 'auto'">
            Uses the uploaded file's own dimensions. Falls back to 16:9 for a link or a file with none.
        </Text>

        <div v-if="content.aspect === 'custom'" class="grid gap-4 md:grid-cols-2">
            <Input
                v-model="content.customAspect"
                label="Custom ratio"
                placeholder="16:10"
                description="Width and height, e.g. 16:10. Falls back to 16:9 if it is not a pair of numbers."
            />
        </div>

        <div class="flex flex-col gap-4">
            <Switch v-model="content.autoplay" label="Autoplay (muted)" align="left" />
            <Switch v-model="content.loop" label="Loop" align="left" />
            <Switch v-model="content.muted" label="Muted by default" align="left" />
            <Switch v-model="content.controls" label="Show controls" align="left" />
            <Switch v-model="content.hasBackground" label="Use background color" align="left" />
        </div>

        <HeadingOptions :target="content" />
    </div>
</template>
