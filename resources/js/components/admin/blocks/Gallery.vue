<script setup lang="ts">
import { Switch } from '@/components/ui';
import BlockMedia from './BlockMedia.vue';
import BlockColumns from './BlockColumns.vue';
import BlockRichText from './BlockRichText.vue';
import type { BlockFormProps, Translated } from './fields';
import HeadingOptions from './HeadingOptions.vue';

defineProps<
    BlockFormProps & {
        content: { heading: Translated; columns: number | string; lightbox: boolean; hasBackground: boolean };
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

        <BlockMedia
            :target="content"
            field="media"
            label="Images & videos"
            :types="['image', 'video']"
            multiple
            with-caption
        />

        <BlockColumns :target="content" :choices="[2, 3, 4, 5, 6]" />

        <div class="flex flex-col gap-4">
            <Switch v-model="content.lightbox" label="Open media in a lightbox on click" align="left" />
            <Switch v-model="content.hasBackground" label="Use background color" align="left" />
        </div>

        <HeadingOptions :target="content" />
    </div>
</template>
