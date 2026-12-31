<script setup lang="ts">
import { listUrl } from '@/lib/lists';
import { router, useForm } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';
import AutosaveStatus from '@/components/admin/AutosaveStatus.vue';
import DayPicker from '@/components/admin/DayPicker.vue';
import BreadcrumbsMenu from '@/components/admin/BreadcrumbsMenu.vue';
import ContentChanged from '@/components/admin/ContentChanged.vue';
import BlockBuilder from '@/components/admin/BlockBuilder.vue';
import type { BlockOptions } from '@/components/admin/blocks/fields';
import LayoutFields, { type LayoutForm } from '@/components/admin/LayoutFields.vue';
import EditorActions from '@/components/admin/EditorActions.vue';
import EditorSection from '@/components/admin/EditorSection.vue';
import LanguagesSection from '@/components/admin/LanguagesSection.vue';
import DraftNotice from '@/components/admin/DraftNotice.vue';
import KeptNotice from '@/components/admin/KeptNotice.vue';
import MediaSelector from '@/components/admin/MediaSelector.vue';
import PreviewFrame from '@/components/admin/PreviewFrame.vue';
import RevisionHistory from '@/components/admin/RevisionHistory.vue';
import RecordField from '@/components/admin/fields/RecordField.vue';
import { isTranslatedText, type Currency, type EditorField, type FieldData } from '@/components/admin/fields/types';
import SlugInput from '@/components/admin/SlugInput.vue';
import TranslatedField from '@/components/admin/TranslatedField.vue';
import {
    Accordion,
    AccordionContent,
    AccordionHeading,
    AccordionItem,
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Callout,
    Card,
    Description,
    Heading,
    Input,
    Pillbox,
    PillboxOption,
    Select,
    SelectOption,
    Separator,
    Switch,
    Text,
    Textarea,
} from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { AUTOSAVED, useAutosave, useKeptChanges, type KeptChanges } from '@/lib/autosave';
import { UNSAVED_CHANGES, warnWhenDirty } from '@/lib/dirty';
import { useHiddenLanguages } from '@/lib/hidden-languages';
import { blockGroups, plainGroup } from '@/lib/missing-texts';
import type { SavedDraft } from '@/lib/drafts';
import { useAddressFromTitle } from '@/lib/slugs';
import { postJson } from '@/lib/http';
import {
    layoutPayload,
    mediaFieldKinds,
    mediaPayload,
    ogImageCrops,
    type CropVariant,
    type LocalizedMedia,
    type MediaValue,
} from '@/lib/media';
import type { BlockTypeOption, EditorBlock, LinkedBlocks } from '@/lib/blocks';
import {
    clearErrorsOnChange,
    ENDED,
    errorSummary,
    saveMode,
    savedStatus,
    showStatus,
    statusColors,
    type StatusLabel,
} from '@/lib/saving';
import { firstTakeDownDay, relativeTime } from '@/lib/time';
import { clearFailures, toast } from '@/lib/toast';

type Translated = Record<string, string>;

interface EditorForm {
    version: string;
    title: Translated;
    description: Translated;
    slugs: Translated;
    status: string;
    published_at: string | null;
    unpublish_at: string | null;
    published_locales: string[];
    noindex: boolean;
    members_only: boolean;
    categories: (number | string)[];
    layout: LayoutForm;
    values: FieldData;
    media: LocalizedMedia;
    stock: string;
    loaded_stock: number | null;
}

const props = defineProps<{
    record: { id: number; title: string; updated_at: string };
    record_type: {
        key: string;
        name: string;
        item_name: string;
        admin_only: boolean;
        sellable: boolean;
        slug_prefix: string;
    };
    fields: EditorField[];
    form: EditorForm;
    blocks: EditorBlock[];
    can_draft: boolean;
    draft: SavedDraft | null;
    kept: KeptChanges | null;
    restored_from: string | null;
    block_types: BlockTypeOption[];
    block_options: BlockOptions;
    linked_blocks: LinkedBlocks;
    draft_links: Record<string, string>;
    draft_days: number;
    locale: string;
    default_locale: string;
    locales: { code: string; name: string }[];
    statuses: StatusLabel[];
    categories: { id: number; name: string }[];
    menus: { key: string; label: string }[];
    app_url: string;
    members: boolean;
    currency: Currency;
    can: { developer: boolean; create_categories: boolean };
}>();

const TRANSLATED = ['title', 'description', 'slugs'];

const clone = <T>(value: T): T => JSON.parse(JSON.stringify(value)) as T;

const form = useForm<EditorForm>(clone(props.form));
const blocks = ref<EditorBlock[]>(clone(props.blocks));
const savedBlocks = ref(JSON.stringify(props.blocks));
const blocksChanged = computed(() => JSON.stringify(blocks.value) !== savedBlocks.value);

clearErrorsOnChange(form, () => ({ ...form.data(), data: form.values, blocks: blocks.value }));

const locale = ref(props.locale);
const setTitle = useAddressFromTitle(form, (code) => props.record_type.admin_only || Boolean(props.form.slugs[code]));
const changedElsewhere = ref(false);
const changedBy = ref<string | null>(null);

const multiLocale = computed(() => props.locales.length > 1);
const codes = computed(() => props.locales.map((option) => option.code));
const ended = computed(
    () => form.status === 'published' && form.unpublish_at !== null && Date.parse(form.unpublish_at) <= Date.now(),
);
const status = computed(() => (ended.value ? ENDED : props.statuses.find((option) => option.value === form.status)));
const canEnd = computed(() => ['published', 'scheduled'].includes(form.status));
const pathPrefix = computed(
    () =>
        `${props.app_url}/${locale.value === props.default_locale ? '' : `${locale.value}/`}${props.record_type.slug_prefix}/`,
);
const base = computed(() => `/admin/records/${props.record_type.key}`);
const heading = computed(() => props.record.title || 'Untitled');
const stockBefore = computed(() =>
    props.record_type.sellable && props.fields.some((field) => field.key === 'sku') ? 'sku' : null,
);

const builder = ref<InstanceType<typeof BlockBuilder> | null>(null);
const seo = ref<InstanceType<typeof EditorSection> | null>(null);
const textFields = computed(() => props.fields.filter(isTranslatedText));
const textGroups = computed(() => [
    plainGroup('top', [form.title, ...textFields.value.map((field) => form.values[field.key])]),
    ...blockGroups(blocks.value, props.default_locale, (block) => builder.value?.reveal(block)),
    plainGroup('seo', [form.description], () => seo.value?.show()),
]);

watch(locale, (code) => {
    const url = new URL(window.location.href);

    if (code === props.default_locale) {
        url.searchParams.delete('locale');
    } else {
        url.searchParams.set('locale', code);
    }

    window.history.replaceState(window.history.state, '', url);
});

watch(
    () => form.categories,
    (selected) => {
        if (!props.can.create_categories && selected.some((value) => typeof value === 'string')) {
            form.categories = selected.filter((value) => typeof value === 'number');
        }
    },
);

function switchLocale(): void {
    const index = codes.value.indexOf(locale.value);

    locale.value = codes.value[(index + 1) % codes.value.length] ?? locale.value;
}

function revealErrors(errors: Record<string, string>): void {
    for (const key of Object.keys(errors)) {
        const [field, code] = key.split('.');

        if (field && code && TRANSLATED.includes(field) && codes.value.includes(code)) {
            locale.value = code;

            return;
        }

        const [, , dataLocale] = key.split('.');

        if ((field === 'data' || field === 'media') && dataLocale && codes.value.includes(dataLocale)) {
            locale.value = dataLocale;

            return;
        }
    }
}

function fieldLocale(field: EditorField): string {
    return field.translatable ? locale.value : props.default_locale;
}

function fieldMedia(field: EditorField): MediaValue[] {
    return form.media[field.key]?.[fieldLocale(field)] ?? [];
}

function setFieldMedia(field: EditorField, items: MediaValue[]): void {
    form.media = { ...form.media, [field.key]: { ...form.media[field.key], [fieldLocale(field)]: items } };
}

const fieldCrops: Record<string, Record<string, CropVariant>> = {
    photo: { default: { label: 'Square', w: 800, h: 800 } },
    'media-gallery': { default: { label: 'Original', q: 80, fm: 'jpg' } },
};

function payload({ values, ...data }: EditorForm) {
    return {
        ...data,
        layout: layoutPayload(data.layout),
        media: mediaPayload(data.media),
        data: values,
        locale: locale.value,
        categories: data.categories.filter((value) => typeof value === 'number'),
        new_categories: data.categories.filter((value) => typeof value === 'string'),
        blocks: props.record_type.admin_only
            ? undefined
            : blocks.value.map((block) => ({
                  id: typeof block.id === 'number' ? block.id : null,
                  type: block.type,
                  content: block.content,
              })),
    };
}

const basePath = computed(() => `/admin/records/${props.record_type.key}/${props.record.id}`);

const dirty = () => form.isDirty || blocksChanged.value;

const keptChanges = useKeptChanges(() => props.kept);
const autosaveOff = computed(() => keptChanges.value !== null && !keptChanges.value.shown);
const autosave = useAutosave({
    url: () => `${basePath.value}/autosave`,
    body: () => payload(form.data()),
    dirty,
    blocked: () => form.processing || autosaveOff.value,
    onChanged: (by) => (changedBy.value = by),
});
const { status: autosaveStatus } = autosave;
const shownAutosave = computed(() => (autosaveOff.value ? 'off' : autosaveStatus.value));
const autosaves = computed(() => !autosaveOff.value && !['failed', 'signed-out'].includes(autosaveStatus.value));

warnWhenDirty(
    () => dirty() && !form.processing,
    () => (autosaveStatus.value === 'kept' ? AUTOSAVED : UNSAVED_CHANGES),
);

const previewUrl = ref<string | null>(null);
const previewing = ref(false);

async function preview(): Promise<void> {
    previewing.value = true;
    clearFailures('preview');

    try {
        const { url } = await postJson<{ url: string }>(
            `${base.value}/${props.record.id}/preview`,
            payload(form.data()),
        );
        const scheme = document.documentElement.classList.contains('dark') ? 'dark' : 'light';

        previewUrl.value = `${url}?_scheme=${scheme}`;
    } catch {
        toast({ text: 'The preview could not be opened. Try again.', variant: 'danger', about: 'preview' });
    } finally {
        previewing.value = false;
    }
}

function showSaved(): void {
    form.defaults(clone(props.form));
    form.reset();
    blocks.value = clone(props.blocks);
    savedBlocks.value = JSON.stringify(props.blocks);
    autosave.reset();
}

async function save(url: string, onSaved: () => void, onFailed?: () => void): Promise<void> {
    await autosave.settle();
    form.transform(payload).put(url, {
        preserveScroll: true,
        onSuccess: onSaved,
        onNetworkError: () => onFailed?.(),
        onHttpException: () => onFailed?.(),
        onError: (errors) => {
            onFailed?.();

            if (errors.version) {
                changedElsewhere.value = true;
                changedBy.value = errors.version;

                return;
            }

            revealErrors(errors);
            toast({ text: errorSummary(errors), variant: 'danger' });
        },
        onFinish: autosave.track,
    });
}

const hiddenLanguages = useHiddenLanguages({
    locales: () => props.locales,
    groups: () => textGroups.value,
    published: () => form.published_locales,
    waiting: () => !props.can_draft || props.draft !== null,
    turnOn: (added) => {
        const publishNow = !dirty();
        form.published_locales = [...form.published_locales, ...added];

        if (publishNow) {
            publish();
        }
    },
});

function saveLive(onFailed?: () => void): void {
    const hidden = hiddenLanguages.changed();

    save(
        basePath.value,
        () => {
            showSaved();

            if (form.status === 'published') {
                hiddenLanguages.published(hidden);
            }
        },
        onFailed,
    );
}

function update(): void {
    saveLive();
}

function publish(): void {
    const status = form.status;
    form.status = 'published';

    saveLive(() => (form.status = status));
}

function submit(): void {
    if (mode.value === 'changes') {
        saveDraft();
    } else {
        update();
    }
}

function saveDraft(): void {
    const stock = form.stock;

    save(`${basePath.value}/draft`, () => {
        showSaved();

        if (form.stock !== stock) {
            form.stock = stock;
            toast({ text: 'Stock is saved when you publish.', variant: 'warning' });
        }
    });
}

const publishing = computed(() => props.can_draft && form.status === 'published');

const mode = computed(() =>
    saveMode({
        hasStatus: !props.record_type.admin_only,
        live: props.can_draft,
        status: form.status,
        savedStatus: props.form.status,
    }),
);
const nothingToPublish = computed(
    () => mode.value === 'changes' && !dirty() && !props.draft && !props.restored_from && !keptChanges.value?.shown,
);
const keepWith = computed(() => {
    if (publishing.value) {
        return 'Save draft or Publish changes';
    }

    return mode.value === 'publish' && form.status === 'draft' ? 'Save draft' : 'Save';
});

function hasError(...fields: string[]): boolean {
    return Object.keys(form.errors).some((key) => fields.some((field) => key.startsWith(field)));
}

const showHistory = ref(false);

function editUrl(options: { restore?: number; kept?: number } = {}): string {
    const params = new URLSearchParams();

    if (locale.value !== props.default_locale) {
        params.set('locale', locale.value);
    }

    for (const [key, value] of Object.entries(options)) {
        params.set(key, String(value));
    }

    const query = params.toString();

    return `${basePath.value}/edit${query ? `?${query}` : ''}`;
}

function restoreRevision(id: number): void {
    showHistory.value = false;
    router.visit(editUrl({ restore: id }));
}
</script>

<template>
    <AdminLayout :title="`Edit ${record.title || record_type.name}`">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem :href="listUrl(base)">{{ record_type.name }}</BreadcrumbsItem>
                <BreadcrumbsItem>{{ heading }}</BreadcrumbsItem>
            </Breadcrumbs>
            <BreadcrumbsMenu :title="heading" :parent="{ label: record_type.name, href: base }" />
        </template>

        <form class="grid grid-cols-1 items-stretch gap-10 md:grid-cols-5" novalidate @submit.prevent="submit">
            <div class="grid min-w-0 grid-cols-1 content-start gap-6 md:col-span-3">
                <ContentChanged
                    v-model:open="changedElsewhere"
                    :by="changedBy"
                    :autosaves="autosaves"
                    :before="autosave.flush"
                />
                <Callout
                    v-if="restored_from"
                    variant="warning"
                    icon="clock"
                    :heading="`Showing the version from ${relativeTime(restored_from)}`"
                    :text="`Click ${keepWith} to keep it, or discard it to go back to what is saved.`"
                >
                    <template #actions>
                        <Button size="sm" :href="editUrl()">Discard</Button>
                    </template>
                </Callout>
                <template v-else>
                    <KeptNotice
                        v-if="keptChanges"
                        :kept="keptChanges"
                        :show-url="editUrl({ kept: 1 })"
                        :url="`${basePath}/autosave`"
                        :before="autosave.settle"
                    />
                    <DraftNotice v-if="draft" :draft="draft" :url="`${basePath}/draft`" :before="autosave.settle" />
                </template>

                <TranslatedField
                    label="Title"
                    :locale="locale"
                    :multi-locale="multiLocale"
                    :error="form.errors[`title.${locale}`]"
                    :texts="form.title"
                    @switch-locale="switchLocale"
                >
                    <Input
                        :key="`title-${locale}`"
                        :model-value="form.title[locale]"
                        @update:model-value="setTitle(locale, String($event ?? ''))"
                    />
                </TranslatedField>

                <template v-if="fields.length > 0 || record_type.sellable">
                    <fieldset class="grid gap-2">
                        <div class="grid grid-cols-1 gap-6 md:grid-cols-2">
                            <template v-for="field in fields" :key="field.key">
                                <Input
                                    v-if="field.key === stockBefore"
                                    v-model="form.stock"
                                    type="number"
                                    min="0"
                                    step="1"
                                    label="Stock"
                                    placeholder="Not tracked"
                                    description="Leave empty to sell without counting."
                                    :error="form.errors.stock"
                                />
                                <div v-if="mediaFieldKinds(field.type)" class="md:col-span-2">
                                    <MediaSelector
                                        :key="`field-media-${field.key}-${fieldLocale(field)}`"
                                        :model-value="fieldMedia(field)"
                                        :localized="form.media[field.key]"
                                        :label="field.label"
                                        :help="field.help"
                                        :types="mediaFieldKinds(field.type) ?? []"
                                        :multiple="field.type === 'media-gallery'"
                                        :with-caption="field.type === 'media-gallery'"
                                        :private="field.type === 'document' && record_type.admin_only"
                                        :crops="fieldCrops[field.type]"
                                        :locale="field.translatable && multiLocale ? locale : undefined"
                                        :error="form.errors[`media.${field.key}.${fieldLocale(field)}`]"
                                        @update:model-value="setFieldMedia(field, $event)"
                                        @change-locale="switchLocale"
                                    />
                                </div>
                                <div v-else :class="{ 'md:col-span-2': !field.compact }">
                                    <RecordField
                                        :field="field"
                                        :data="form.values"
                                        :locale="locale"
                                        :multi-locale="multiLocale"
                                        :errors="form.errors"
                                        :currency="currency"
                                        :record-id="record.id"
                                        @switch-locale="switchLocale"
                                    />
                                </div>
                            </template>
                            <Input
                                v-if="record_type.sellable && stockBefore === null"
                                v-model="form.stock"
                                type="number"
                                min="0"
                                step="1"
                                label="Stock"
                                placeholder="Not tracked"
                                description="Leave empty to sell without counting."
                                :error="form.errors.stock"
                            />
                        </div>
                    </fieldset>

                    <Separator v-if="!record_type.admin_only" />
                </template>

                <template v-if="!record_type.admin_only">
                    <fieldset class="grid min-w-0 grid-cols-1 gap-2 pb-6">
                        <Heading :level="2">Content</Heading>
                        <Description
                            >Build and customize this {{ record_type.item_name }} using flexible content
                            blocks.</Description
                        >

                        <div class="mt-4">
                            <BlockBuilder
                                ref="builder"
                                v-model="blocks"
                                :block-types="block_types"
                                :locale="locale"
                                :multi-locale="multiLocale"
                                :options="block_options"
                                :linked-blocks="linked_blocks"
                                :errors="form.errors"
                                @switch-locale="switchLocale"
                                exclude-type="record"
                                :exclude-id="record.id"
                            />
                        </div>
                    </fieldset>

                    <Separator />
                </template>

                <template v-if="!record_type.admin_only">
                    <EditorSection
                        ref="seo"
                        data-text-group="seo"
                        heading="SEO settings"
                        :description="`Manage how this ${record_type.item_name} appears in search results.`"
                        :fields="['slugs', 'description', 'media.og_image', 'noindex']"
                        :errors="form.errors"
                    >
                        <TranslatedField
                            label="Web address"
                            :locale="locale"
                            :multi-locale="multiLocale"
                            :error="form.errors[`slugs.${locale}`]"
                            @switch-locale="switchLocale"
                        >
                            <SlugInput
                                :key="`slugs-${locale}`"
                                v-model="form.slugs[locale]"
                                :prefix="pathPrefix"
                                :error="form.errors[`slugs.${locale}`]"
                            />
                        </TranslatedField>

                        <TranslatedField
                            label="Description"
                            :locale="locale"
                            :multi-locale="multiLocale"
                            :error="form.errors[`description.${locale}`]"
                            :texts="form.description"
                            @switch-locale="switchLocale"
                        >
                            <Textarea :key="`description-${locale}`" v-model="form.description[locale]" :rows="3" />
                        </TranslatedField>

                        <MediaSelector
                            :key="`og-image-${locale}`"
                            v-model="form.media.og_image![locale]!"
                            :localized="form.media.og_image"
                            label="Share image"
                            :types="['image']"
                            :crops="ogImageCrops"
                            :locale="multiLocale ? locale : undefined"
                            :error="form.errors[`media.og_image.${locale}`]"
                            @change-locale="switchLocale"
                        />

                        <Switch
                            v-model="form.noindex"
                            :label="`Discourage search engines from indexing this ${record_type.item_name}`"
                            :description="`Adds a noindex tag to this ${record_type.item_name} only and leaves it out of the sitemap.`"
                            align="left"
                        />
                    </EditorSection>

                    <Separator />

                    <LayoutFields
                        v-model="form.layout"
                        name="record"
                        :menus="menus"
                        :developer="can.developer"
                        :errors="form.errors"
                        :description="`Optional design overrides for this ${record_type.item_name}’s page.`"
                        :css-description="`Add custom CSS rules that apply only to this ${record_type.item_name}’s page.`"
                    />
                </template>
            </div>

            <div class="mb-28 md:col-span-2 md:mb-0" data-side-card>
                <Card class="flex flex-col gap-6 md:sticky md:top-24">
                    <Accordion>
                        <template v-if="!record_type.admin_only">
                            <AccordionItem
                                :expanded="hasError('status', 'published_at', 'unpublish_at')"
                                data-status-section
                            >
                                <AccordionHeading>
                                    <div class="flex flex-1 items-center justify-between">
                                        Status
                                        <Text :class="statusColors[status?.color ?? 'zinc']">{{ status?.label }}</Text>
                                    </div>
                                </AccordionHeading>
                                <AccordionContent class="mt-3 flex flex-col gap-6">
                                    <Select
                                        v-model="form.status"
                                        variant="listbox"
                                        aria-label="Status"
                                        placeholder="Choose status"
                                        :error="form.errors.status"
                                    >
                                        <SelectOption
                                            v-for="option in statuses"
                                            :key="option.value"
                                            :value="option.value"
                                            >{{ option.label }}</SelectOption
                                        >
                                    </Select>
                                    <DayPicker
                                        v-if="form.status === 'scheduled'"
                                        v-model="form.published_at"
                                        label="Publish on"
                                        :error="form.errors.published_at"
                                    />
                                    <DayPicker
                                        v-if="canEnd"
                                        v-model="form.unpublish_at"
                                        label="Take down on"
                                        :error="form.errors.unpublish_at"
                                        :min="firstTakeDownDay(form.status === 'scheduled' ? form.published_at : null)"
                                        clearable
                                    />
                                </AccordionContent>
                            </AccordionItem>

                            <AccordionItem v-if="members">
                                <AccordionHeading>
                                    <div class="flex flex-1 items-center justify-between">
                                        Members only
                                        <Text>{{ form.members_only ? 'Yes' : 'No' }}</Text>
                                    </div>
                                </AccordionHeading>
                                <AccordionContent class="mt-3">
                                    <Switch
                                        v-model="form.members_only"
                                        :label="`Require visitors to sign in to view this ${record_type.item_name}.`"
                                        align="left"
                                    />
                                </AccordionContent>
                            </AccordionItem>

                            <LanguagesSection
                                v-if="multiLocale"
                                v-model="form.published_locales"
                                v-model:locale="locale"
                                :locales="locales"
                                :default-locale="default_locale"
                                :groups="textGroups"
                                :error="form.errors.published_locales"
                            />
                        </template>

                        <AccordionItem :expanded="hasError('categories', 'new_categories')">
                            <AccordionHeading>
                                <div class="flex flex-1 items-center justify-between">
                                    Categories
                                    <Text>{{
                                        form.categories.length === 0 ? 'Not set' : `${form.categories.length} selected`
                                    }}</Text>
                                </div>
                            </AccordionHeading>
                            <AccordionContent class="mt-3">
                                <Pillbox
                                    v-model="form.categories"
                                    variant="combobox"
                                    aria-label="Categories"
                                    placeholder="Add a category…"
                                    :creatable="can.create_categories"
                                    :error="form.errors.categories"
                                >
                                    <PillboxOption v-for="option in categories" :key="option.id" :value="option.id">{{
                                        option.name
                                    }}</PillboxOption>
                                </Pillbox>
                            </AccordionContent>
                        </AccordionItem>
                    </Accordion>

                    <EditorActions
                        :mode="mode"
                        :saving="form.processing"
                        :previewing="previewing"
                        :preview="!record_type.admin_only"
                        :draft="form.status === 'draft'"
                        :idle="nothingToPublish"
                        :back="listUrl(base)"
                        :status="
                            record_type.admin_only ? undefined : savedStatus(statuses, props.form.status, can_draft)
                        "
                        :autosave="shownAutosave"
                        :edited="record.updated_at"
                        @preview="preview"
                        @publish="publish"
                        @status="showStatus"
                    />

                    <div class="flex items-center gap-2">
                        <AutosaveStatus :status="shownAutosave" :edited="record.updated_at" class="max-md:hidden" />
                        <Button size="xs" variant="ghost" icon="clock" class="ms-auto" @click="showHistory = true"
                            >History</Button
                        >
                    </div>
                </Card>
            </div>
        </form>

        <RevisionHistory v-model:open="showHistory" :url="`${basePath}/revisions`" @restore="restoreRevision" />

        <PreviewFrame
            v-if="previewUrl"
            :src="previewUrl"
            title="Record preview"
            :share-link="draft_links[locale]"
            :share-days="draft_days"
            @share="publishing ? saveDraft() : update()"
            @close="previewUrl = null"
        />
    </AdminLayout>
</template>
