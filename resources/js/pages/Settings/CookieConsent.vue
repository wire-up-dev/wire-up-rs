<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import SaveBar from '@/components/admin/SaveBar.vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import TranslatedField from '@/components/admin/TranslatedField.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { warnWhenDirty } from '@/lib/dirty';
import { Breadcrumbs, BreadcrumbsItem, Button, Editor, Input, Switch, Text } from '@/components/ui';

interface ConsentForm {
    enabled: boolean;
    message: Record<string, string>;
    accept: Record<string, string>;
    decline: Record<string, string>;
    link: Record<string, string>;
}

type LabelField = 'accept' | 'decline' | 'link';

const props = defineProps<{
    form: ConsentForm;
    locale: string;
    locales: { code: string; name: string }[];
    can_edit: boolean;
}>();

const DEFAULT_MESSAGE = '<p>We use cookies to understand how visitors use this site.</p>';

const labelFields: { field: LabelField; label: string; placeholder: string }[] = [
    { field: 'accept', label: 'Accept button', placeholder: 'Accept' },
    { field: 'decline', label: 'Decline button', placeholder: 'Decline' },
    { field: 'link', label: 'Footer link', placeholder: 'Cookie settings' },
];

const form = useForm<ConsentForm>(JSON.parse(JSON.stringify(props.form)));
const codes = computed(() => props.locales.map((option) => option.code));
const multiLocale = computed(() => codes.value.length > 1);
const locale = ref(codes.value.includes(props.locale) ? props.locale : (codes.value[0] ?? props.locale));

warnWhenDirty(() => form.isDirty && !form.processing);

const errorFor = (field: string): string | undefined =>
    (form.errors as Record<string, string | undefined>)[`${field}.${locale.value}`];

function switchLocale(): void {
    const index = codes.value.indexOf(locale.value);

    locale.value = codes.value[(index + 1) % codes.value.length] ?? locale.value;
}

function revealErrors(errors: Record<string, string>): void {
    for (const key of Object.keys(errors)) {
        const code = key.split('.')[1];

        if (code && codes.value.includes(code)) {
            locale.value = code;

            return;
        }
    }
}

function update(): void {
    form.put('/admin/settings/cookie-consent', {
        preserveScroll: true,
        onSuccess: () => form.defaults(),
        onError: revealErrors,
    });
}
</script>

<template>
    <AdminLayout title="Cookie consent">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>Cookie consent</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <form class="grid items-start gap-10 md:grid-cols-5" @submit.prevent="update">
            <div class="space-y-8 md:col-span-3">
                <Switch
                    v-model="form.enabled"
                    align="left"
                    label="Ask visitors before loading analytics"
                    description="Google Analytics and custom code wait until a visitor accepts."
                />

                <TranslatedField
                    label="Message"
                    :locale="locale"
                    :multi-locale="multiLocale"
                    :error="errorFor('message')"
                    :texts="form.message"
                    @switch-locale="switchLocale"
                >
                    <Editor
                        :key="`message-${locale}`"
                        v-model="form.message[locale]"
                        toolbar="bold italic | link | badge | source"
                        placeholder="We use cookies to understand how visitors use this site."
                    />
                </TranslatedField>

                <div class="grid gap-6 sm:grid-cols-3">
                    <TranslatedField
                        v-for="option in labelFields"
                        :key="option.field"
                        :label="option.label"
                        :locale="locale"
                        :multi-locale="multiLocale"
                        :error="errorFor(option.field)"
                        :texts="form[option.field]"
                        @switch-locale="switchLocale"
                    >
                        <Input
                            :key="`${option.field}-${locale}`"
                            v-model="form[option.field][locale]"
                            :placeholder="option.placeholder"
                        />
                    </TranslatedField>
                </div>

                <SaveBar v-if="can_edit" sticky :loading="form.processing" />
            </div>

            <div class="md:sticky md:top-20 md:col-span-2">
                <Text class="mb-3">Preview</Text>
                <div class="space-y-4 rounded-lg border border-zinc-200 p-5 dark:border-zinc-700" data-consent-preview>
                    <div
                        class="text-sm text-zinc-700 dark:text-zinc-200 [&_a]:underline"
                        v-html="form.message[locale] || DEFAULT_MESSAGE"
                    />
                    <div class="flex gap-2 text-sm font-medium">
                        <span
                            class="rounded-md bg-zinc-100 px-3 py-1.5 text-zinc-800 dark:bg-white/10 dark:text-white"
                            >{{ form.decline[locale] || 'Decline' }}</span
                        >
                        <span class="rounded-md bg-zinc-800 px-3 py-1.5 text-white dark:bg-white dark:text-zinc-800">{{
                            form.accept[locale] || 'Accept'
                        }}</span>
                    </div>
                </div>
            </div>
        </form>
    </AdminLayout>
</template>
