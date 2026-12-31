<script setup lang="ts">
import { Switch } from '@/components/ui';
import BlockMedia from './BlockMedia.vue';
import BlockRichText from './BlockRichText.vue';
import type { BlockFormProps, Translated } from './fields';
import HeadingOptions from './HeadingOptions.vue';

defineProps<BlockFormProps & { content: { heading: Translated; intro: Translated; hasBackground: boolean } }>();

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
        <BlockMedia :target="content" field="audio" label="Audio file" :types="['audio']" />
        <Switch v-model="content.hasBackground" label="Use background color" align="left" />

        <HeadingOptions :target="content" />
    </div>
</template>
