<script setup lang="ts">
import { Switch, Text } from '@/components/ui';
import BlockText from './BlockText.vue';
import type { BlockFormProps, Translated } from './fields';

defineProps<
    BlockFormProps & {
        content: {
            previousLabel: Translated;
            nextLabel: Translated;
            showTitles: boolean;
            sameCategory: boolean;
            hasBackground: boolean;
        };
    }
>();

defineEmits<{ switchLocale: [] }>();
</script>

<template>
    <div class="flex flex-col gap-6">
        <Text>Only shows on a record, linking to the ones published before and after it.</Text>

        <div class="grid gap-4 md:grid-cols-2">
            <BlockText
                :target="content"
                field="previousLabel"
                label="Previous label"
                note="Defaults to “Previous”"
                :locale="locale"
                :multi-locale="multiLocale"
                @switch-locale="$emit('switchLocale')"
            />
            <BlockText
                :target="content"
                field="nextLabel"
                label="Next label"
                note="Defaults to “Next”"
                :locale="locale"
                :multi-locale="multiLocale"
                @switch-locale="$emit('switchLocale')"
            />
        </div>

        <Switch v-model="content.showTitles" label="Show the record titles" align="left" />
        <Switch v-model="content.sameCategory" label="Stay within the same category" align="left" />
        <Switch v-model="content.hasBackground" label="Use background color" align="left" />
    </div>
</template>
