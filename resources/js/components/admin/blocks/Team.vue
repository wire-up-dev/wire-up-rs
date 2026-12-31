<script setup lang="ts">
import { Input, Label, Radio, RadioGroup, Switch } from '@/components/ui';
import { squareCrops } from '@/lib/media';
import BlockMedia from './BlockMedia.vue';
import BlockColumns from './BlockColumns.vue';
import BlockItems from './BlockItems.vue';
import BlockRichText from './BlockRichText.vue';
import BlockText from './BlockText.vue';
import { translatedText, type BlockFormProps, type Translated } from './fields';
import HeadingOptions from './HeadingOptions.vue';

type Socials = {
    email: string | null;
    website: string | null;
    linkedin: string | null;
    x: string | null;
    instagram: string | null;
};

type Item = { id?: string; name: Translated; role: Translated; bio: Translated; socials: Socials };

const props = defineProps<
    BlockFormProps & {
        content: {
            heading: Translated;
            intro: Translated;
            items: Item[];
            layout: string;
            columns: number | string;
            hasBackground: boolean;
        };
    }
>();

defineEmits<{ switchLocale: [] }>();

const socialFields: { key: keyof Socials; label: string; placeholder: string }[] = [
    { key: 'email', label: 'Email', placeholder: 'name@example.com' },
    { key: 'website', label: 'Website', placeholder: 'https://example.com' },
    { key: 'linkedin', label: 'LinkedIn', placeholder: 'https://linkedin.com/in/username' },
    { key: 'x', label: 'X (Twitter)', placeholder: 'https://x.com/username' },
    { key: 'instagram', label: 'Instagram', placeholder: 'https://instagram.com/username' },
];

const title = (item: Item) => translatedText(item.name, props.locale).replace(/\s+/g, ' ').trim().slice(0, 50);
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

        <BlockItems v-model="content.items" label="Members" noun="Member" :block-type="blockType" :title="title">
            <template #default="{ item }">
                <BlockMedia :target="item" field="photo" label="Photo" :types="['image']" :crops="squareCrops" />
                <div class="grid gap-4 md:grid-cols-2">
                    <BlockText
                        :target="item"
                        field="name"
                        label="Name"
                        :locale="locale"
                        :multi-locale="multiLocale"
                        @switch-locale="$emit('switchLocale')"
                    />
                    <BlockText
                        :target="item"
                        field="role"
                        label="Role"
                        :locale="locale"
                        :multi-locale="multiLocale"
                        @switch-locale="$emit('switchLocale')"
                    />
                </div>
                <BlockRichText
                    :target="item"
                    field="bio"
                    label="Bio"
                    :locale="locale"
                    :multi-locale="multiLocale"
                    @switch-locale="$emit('switchLocale')"
                />
                <div class="flex flex-col gap-3">
                    <Label>Social links</Label>
                    <div class="grid gap-4 md:grid-cols-2">
                        <Input
                            v-for="social in socialFields"
                            :key="social.key"
                            v-model="item.socials[social.key]"
                            :label="social.label"
                            :placeholder="social.placeholder"
                            :openable="social.key !== 'email'"
                        />
                    </div>
                </div>
            </template>
        </BlockItems>

        <RadioGroup v-model="content.layout" variant="segmented" label="Layout">
            <Radio value="circle" label="Circle" />
            <Radio value="card" label="Card" />
            <Radio value="overlay" label="Overlay" />
            <Radio value="portrait" label="Portrait" />
        </RadioGroup>

        <BlockColumns :target="content" :choices="[2, 3, 4]" />

        <Switch v-model="content.hasBackground" label="Use background color" align="left" />

        <HeadingOptions :target="content" />
    </div>
</template>
