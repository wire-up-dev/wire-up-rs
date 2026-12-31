<script setup lang="ts">
import { Callout, Radio, RadioGroup, Switch } from '@/components/ui';
import BlockText from './BlockText.vue';
import BlockRichText from './BlockRichText.vue';
import type { BlockFormProps, Translated } from './fields';
import HeadingOptions from './HeadingOptions.vue';

defineProps<
    BlockFormProps & {
        content: {
            heading: Translated;
            intro: Translated;
            layout: string;
            askName: boolean;
            namePlaceholder: Translated;
            emailPlaceholder: Translated;
            buttonText: Translated;
            successMessage: Translated;
            privacyNote: Translated;
            align: string;
            hasBackground: boolean;
        };
    }
>();

defineEmits<{ switchLocale: [] }>();
</script>

<template>
    <div class="flex flex-col gap-6">
        <Callout
            v-if="!options.newsletter_connected"
            icon="information-circle"
            variant="secondary"
            text="Sign-ups are kept in the Inbox. Connect Mailchimp, Kit or Buttondown in Settings → Integrations to add them to your list as well."
        />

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
            label="Intro"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />

        <RadioGroup v-model="content.layout" variant="segmented" label="Layout">
            <Radio value="inline" label="One line" />
            <Radio value="stacked" label="Stacked" />
        </RadioGroup>

        <Switch v-model="content.askName" label="Ask for a first name" align="left" />

        <BlockText
            v-if="content.askName"
            :target="content"
            field="namePlaceholder"
            label="First name placeholder"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />
        <BlockText
            :target="content"
            field="emailPlaceholder"
            label="Email placeholder"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />
        <BlockText
            :target="content"
            field="buttonText"
            label="Button text"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />
        <BlockRichText
            :target="content"
            field="successMessage"
            label="Success message"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />
        <BlockRichText
            :target="content"
            field="privacyNote"
            label="Small print"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />

        <div class="grid gap-4 md:grid-cols-2">
            <RadioGroup v-model="content.align" variant="segmented" label="Alignment">
                <Radio value="left" icon="bars-3-bottom-left" label="Left" />
                <Radio value="center" icon="bars-3" label="Center" />
            </RadioGroup>
            <Switch v-model="content.hasBackground" label="Use background color" align="left" />
        </div>

        <HeadingOptions :target="content" />
    </div>
</template>
