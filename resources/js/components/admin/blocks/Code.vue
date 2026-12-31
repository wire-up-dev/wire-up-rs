<script setup lang="ts">
import { Input, Select, SelectOption, Switch, Textarea } from '@/components/ui';
import BlockRichText from './BlockRichText.vue';
import type { BlockFormProps, Translated } from './fields';
import HeadingOptions from './HeadingOptions.vue';

defineProps<
    BlockFormProps & {
        content: {
            heading: Translated;
            intro: Translated;
            code: string | null;
            language: string;
            filename: string | null;
            wrap: boolean;
            hasBackground: boolean;
        };
    }
>();

defineEmits<{ switchLocale: [] }>();

const languages = {
    plaintext: 'Plain text',
    bash: 'Shell / Bash',
    php: 'PHP',
    javascript: 'JavaScript',
    typescript: 'TypeScript',
    html: 'HTML',
    css: 'CSS',
    json: 'JSON',
    yaml: 'YAML',
    sql: 'SQL',
    markdown: 'Markdown',
};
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

        <Textarea v-model="content.code" label="Code" :rows="12" class="font-mono text-sm" />

        <div class="grid gap-4 md:grid-cols-2">
            <Select v-model="content.language" variant="listbox" searchable label="Language">
                <SelectOption v-for="(name, value) in languages" :key="value" :value="value" :label="name" />
            </Select>

            <Input v-model="content.filename" label="Filename" placeholder="Optional, e.g. app/Models/Page.php" />
        </div>

        <Switch v-model="content.wrap" label="Wrap long lines" align="left" />
        <Switch v-model="content.hasBackground" label="Use background color" align="left" />

        <HeadingOptions :target="content" />
    </div>
</template>
