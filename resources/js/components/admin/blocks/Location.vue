<script setup lang="ts">
import { ColorPicker, Input, Radio, RadioGroup, Switch } from '@/components/ui';
import BlockRichText from './BlockRichText.vue';
import BlockText from './BlockText.vue';
import type { BlockFormProps, Translated } from './fields';
import HeadingOptions from './HeadingOptions.vue';

defineProps<
    BlockFormProps & {
        content: {
            heading: Translated;
            map: string | null;
            name: Translated;
            address: Translated;
            phone: string | null;
            email: string | null;
            hours: Translated;
            hasBackground: boolean;
            reverseLayout: boolean;
            bg: string | null;
            textColor: string | null;
            columnSplit: string;
            directions: { enabled: boolean; text: Translated; bg: string | null; textColor: string | null };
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

        <Input
            v-model="content.map"
            label="Map address or embed URL"
            placeholder="123 Main St, Springfield"
            description="Enter an address, or paste a Google Maps embed URL."
            openable
        />

        <BlockText
            :target="content"
            field="name"
            label="Name"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />
        <BlockRichText
            :target="content"
            field="address"
            label="Address"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />

        <div class="grid gap-4 sm:grid-cols-2">
            <Input v-model="content.phone" type="tel" label="Phone" placeholder="+1 555 123 4567" />
            <Input v-model="content.email" type="email" label="Email" placeholder="hello@example.com" />
        </div>

        <BlockRichText
            :target="content"
            field="hours"
            label="Opening hours"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />

        <div class="flex flex-col gap-4">
            <Switch v-model="content.hasBackground" label="Use background color" align="left" />
            <Switch v-model="content.reverseLayout" label="Display map on the right" align="left" />
        </div>

        <div v-if="content.hasBackground" class="grid gap-4 md:grid-cols-2">
            <ColorPicker v-model="content.bg" clearable label="Background color" placeholder="Theme" />
            <ColorPicker v-model="content.textColor" clearable label="Text color" placeholder="Theme" />
        </div>

        <RadioGroup v-model="content.columnSplit" variant="segmented" label="Column split">
            <Radio value="even" label="Even" />
            <Radio value="text-wide" label="Wider text" />
            <Radio value="image-wide" label="Wider map" />
        </RadioGroup>

        <Switch v-model="content.directions.enabled" label="Show a directions button" align="left" />

        <div v-if="content.directions.enabled" class="grid gap-4 md:grid-cols-2">
            <BlockText
                :target="content"
                field="directions.text"
                label="Button text"
                :locale="locale"
                :multi-locale="multiLocale"
                @switch-locale="$emit('switchLocale')"
            />
            <div class="grid grid-cols-2 gap-4">
                <ColorPicker v-model="content.directions.bg" clearable label="Button color" placeholder="Theme" />
                <ColorPicker v-model="content.directions.textColor" clearable label="Text color" placeholder="Theme" />
            </div>
        </div>

        <HeadingOptions :target="content" />
    </div>
</template>
