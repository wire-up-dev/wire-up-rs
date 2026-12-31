<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import MediaSelector from '@/components/admin/MediaSelector.vue';
import SaveBar from '@/components/admin/SaveBar.vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import TranslatedField from '@/components/admin/TranslatedField.vue';
import { clearErrorsOnChange } from '@/lib/saving';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { warnWhenDirty } from '@/lib/dirty';
import { attachmentPayload, type CropVariant, type MediaValue } from '@/lib/media';
import { Breadcrumbs, BreadcrumbsItem, Heading, Icon, Input, Separator, Switch, Text, Textarea } from '@/components/ui';

interface IdentityForm {
    title: Record<string, string>;
    description: Record<string, string>;
    favicon: MediaValue | null;
    default_og_image: MediaValue | null;
    noindex: boolean;
}

const props = defineProps<{
    form: IdentityForm;
    locale: string;
    locales: { code: string; name: string }[];
    host: string;
    can_edit: boolean;
}>();

const faviconCrops: Record<string, CropVariant> = { default: { label: 'Favicon', w: 512, h: 512 } };
const shareImageCrops: Record<string, CropVariant> = { default: { label: 'Share image', w: 1200, h: 630 } };

const form = useForm<IdentityForm>(JSON.parse(JSON.stringify(props.form)));
clearErrorsOnChange(form, () => form.data());
const codes = computed(() => props.locales.map((option) => option.code));
const multiLocale = computed(() => codes.value.length > 1);
const locale = ref(codes.value.includes(props.locale) ? props.locale : (codes.value[0] ?? props.locale));

warnWhenDirty(() => form.isDirty && !form.processing);

const favicon = computed({
    get: () => (form.favicon ? [form.favicon] : []),
    set: (items: MediaValue[]) => (form.favicon = items[0] ?? null),
});

const shareImage = computed({
    get: () => (form.default_og_image ? [form.default_og_image] : []),
    set: (items: MediaValue[]) => (form.default_og_image = items[0] ?? null),
});

const title = computed(() => form.title[locale.value] || 'Website title');
const tagline = computed(() => form.description[locale.value] || 'Your site tagline goes here.');
const imageOf = (item: MediaValue | null): string | null => item?.preview_url ?? item?.thumbnail_url ?? null;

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
    form.transform((data) => ({
        ...data,
        favicon: data.favicon ? attachmentPayload(data.favicon) : null,
        default_og_image: data.default_og_image ? attachmentPayload(data.default_og_image) : null,
    })).put('/admin/settings/identity', {
        preserveScroll: true,
        onSuccess: () => form.defaults(),
        onError: revealErrors,
    });
}
</script>

<template>
    <AdminLayout title="Identity">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>Identity</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <form class="grid items-start gap-10 md:grid-cols-5" novalidate @submit.prevent="update">
            <div class="space-y-8 md:col-span-3">
                <TranslatedField
                    label="Title"
                    :locale="locale"
                    :multi-locale="multiLocale"
                    :error="form.errors[`title.${locale}` as keyof IdentityForm]"
                    :texts="form.title"
                    @switch-locale="switchLocale"
                >
                    <Input :key="`title-${locale}`" v-model="form.title[locale]" />
                </TranslatedField>

                <TranslatedField
                    label="Tagline"
                    :locale="locale"
                    :multi-locale="multiLocale"
                    :error="form.errors[`description.${locale}` as keyof IdentityForm]"
                    :texts="form.description"
                    @switch-locale="switchLocale"
                >
                    <Textarea :key="`description-${locale}`" v-model="form.description[locale]" :rows="3" />
                </TranslatedField>

                <MediaSelector
                    v-model="favicon"
                    label="Favicon"
                    :types="['image']"
                    :crops="faviconCrops"
                    :error="form.errors.favicon"
                />

                <MediaSelector
                    v-model="shareImage"
                    label="Default share image"
                    :types="['image']"
                    :crops="shareImageCrops"
                    :error="form.errors.default_og_image"
                />

                <Separator variant="subtle" />

                <Switch
                    v-model="form.noindex"
                    align="left"
                    label="Discourage search engines from indexing this site"
                    description="Adds a noindex tag to every page and blocks crawlers in robots.txt. It is up to search engines to honor this request."
                />

                <SaveBar v-if="can_edit" sticky :loading="form.processing" />
            </div>

            <div class="md:sticky md:top-20 md:col-span-2">
                <Text class="mb-3">This is how your site will appear in search results.</Text>
                <div class="rounded-lg border border-zinc-200 p-5 dark:border-zinc-700">
                    <div class="mb-2 flex items-center gap-3">
                        <div
                            class="flex size-7 shrink-0 items-center justify-center overflow-hidden rounded-full bg-zinc-100 dark:bg-zinc-700"
                        >
                            <img
                                v-if="imageOf(form.favicon)"
                                :src="imageOf(form.favicon)!"
                                alt=""
                                class="size-full object-cover"
                            />
                            <Icon v-else name="globe-alt" variant="mini" class="text-zinc-400" />
                        </div>
                        <div class="min-w-0">
                            <Heading class="truncate text-sm!">{{ title }}</Heading>
                            <Text class="text-xs">{{ host }}</Text>
                        </div>
                    </div>
                    <Heading class="text-xl! text-blue-700 dark:text-blue-400">{{ title }}</Heading>
                    <Text class="text-sm text-zinc-500 dark:text-zinc-300">{{ tagline }}</Text>
                </div>

                <Text class="mt-6 mb-3">And how it appears when shared on social media.</Text>
                <div class="overflow-hidden rounded-lg border border-zinc-200 dark:border-zinc-700">
                    <div class="aspect-[1200/630] bg-zinc-100 dark:bg-zinc-700">
                        <img
                            v-if="imageOf(form.default_og_image)"
                            :src="imageOf(form.default_og_image)!"
                            alt=""
                            class="size-full object-cover"
                        />
                        <div v-else class="flex size-full items-center justify-center">
                            <Icon name="photo" class="text-zinc-400" />
                        </div>
                    </div>
                    <div class="border-t border-zinc-200 px-4 py-3 dark:border-zinc-700">
                        <Text class="text-xs uppercase">{{ host }}</Text>
                        <Heading class="truncate text-sm!">{{ title }}</Heading>
                        <Text class="truncate text-xs text-zinc-500 dark:text-zinc-300">{{ tagline }}</Text>
                    </div>
                </div>
            </div>
        </form>
    </AdminLayout>
</template>
