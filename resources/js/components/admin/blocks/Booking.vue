<script setup lang="ts">
import { Callout, Checkbox, Description, Field, Label, Link, Radio, RadioGroup, Switch } from '@/components/ui';
import BlockRichText from './BlockRichText.vue';
import BlockText from './BlockText.vue';
import type { BlockFormProps, Translated } from './fields';
import HeadingOptions from './HeadingOptions.vue';

defineProps<
    BlockFormProps & {
        content: {
            heading: Translated;
            intro: Translated;
            recordIds: number[];
            align: string;
            showPrices: boolean;
            phone: string;
            submitText: Translated;
            successMessage: Translated;
            hasBackground: boolean;
        };
    }
>();

defineEmits<{ switchLocale: [] }>();
</script>

<template>
    <div class="flex flex-col gap-6">
        <Callout
            v-if="options.services.length === 0"
            icon="information-circle"
            variant="secondary"
            text="Turn on “Take bookings for these records” for a content type in Settings → Content → Content types, then add your services there."
        />
        <Callout v-else-if="!options.bookings_ready" icon="clock" variant="warning" data-availability-missing>
            Visitors can book once you set your hours and time zone.
            <Link href="/admin/settings/bookings">Set availability</Link>
        </Callout>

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

        <Field v-if="options.services.length > 0">
            <Label>Services</Label>
            <Description>Leave all unticked to offer every service.</Description>
            <div class="mt-1 grid gap-3">
                <Checkbox
                    v-for="service in options.services"
                    :key="service.id"
                    v-model="content.recordIds"
                    :value="service.id"
                    :label="service.title"
                />
            </div>
        </Field>

        <RadioGroup v-model="content.align" variant="segmented" label="Heading alignment">
            <Radio value="left" icon="bars-3-bottom-left" label="Left" />
            <Radio value="center" icon="bars-3" label="Center" />
        </RadioGroup>

        <Switch v-model="content.showPrices" label="Show prices" align="left" />

        <RadioGroup v-model="content.phone" variant="segmented" label="Phone number">
            <Radio value="off" label="Don’t ask" />
            <Radio value="optional" label="Optional" />
            <Radio value="required" label="Required" />
        </RadioGroup>

        <BlockText
            :target="content"
            field="submitText"
            label="Button text"
            placeholder="Book now"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />
        <BlockRichText
            :target="content"
            field="successMessage"
            label="Message after booking"
            placeholder="You are booked in. We have sent the details to your email."
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />

        <Switch v-model="content.hasBackground" label="Use background color" align="left" />

        <HeadingOptions :target="content" />
    </div>
</template>
