<script setup lang="ts">
import { Radio, RadioGroup, Switch, Text } from '@/components/ui';
import BlockText from './BlockText.vue';
import type { BlockFormProps, Translated } from './fields';

defineProps<
    BlockFormProps & {
        content: { align: string; separator: string; showHome: boolean; homeLabel: Translated; hasBackground: boolean };
    }
>();

defineEmits<{ switchLocale: [] }>();
</script>

<template>
    <div class="flex flex-col gap-6">
        <Text>The trail is built automatically. Nothing to fill in.</Text>

        <div class="grid gap-4 md:grid-cols-2">
            <RadioGroup v-model="content.align" variant="segmented" label="Alignment">
                <Radio value="left" icon="bars-3-bottom-left" label="Left" />
                <Radio value="center" icon="bars-3" label="Center" />
            </RadioGroup>

            <RadioGroup v-model="content.separator" variant="segmented" label="Separator">
                <Radio value="/" label="/" />
                <Radio value="›" label="›" />
                <Radio value="•" label="•" />
            </RadioGroup>
        </div>

        <Switch v-model="content.showHome" label="Show home link" align="left" />

        <BlockText
            v-if="content.showHome"
            :target="content"
            field="homeLabel"
            label="Home label"
            note="Defaults to “Home”"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />

        <Switch v-model="content.hasBackground" label="Use background color" align="left" />
    </div>
</template>
