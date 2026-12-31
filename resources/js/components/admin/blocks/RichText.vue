<script setup lang="ts">
import { Radio, RadioGroup, Switch } from '@/components/ui';
import BlockRichText from './BlockRichText.vue';
import type { BlockFormProps, Translated } from './fields';
import HeadingOptions from './HeadingOptions.vue';

defineProps<
    BlockFormProps & {
        content: { heading: Translated; body: Translated; width: string; align: string; hasBackground: boolean };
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

        <div class="grid gap-4 md:grid-cols-2">
            <RadioGroup v-model="content.width" variant="segmented" label="Width">
                <Radio value="normal" label="Normal" />
                <Radio value="narrow" label="Narrow" />
            </RadioGroup>

            <RadioGroup v-if="content.width === 'narrow'" v-model="content.align" variant="segmented" label="Alignment">
                <Radio value="left" icon="bars-3-bottom-left" label="Left" />
                <Radio value="center" icon="bars-3" label="Center" />
                <Radio value="right" icon="bars-3-bottom-right" label="Right" />
            </RadioGroup>
        </div>

        <Switch v-model="content.hasBackground" label="Use background color" align="left" />

        <HeadingOptions :target="content" />
    </div>
</template>
