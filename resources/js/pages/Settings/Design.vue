<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { computed, onBeforeUnmount, ref, watchEffect } from 'vue';
import DesignPreview from '@/components/admin/DesignPreview.vue';
import MediaSelector from '@/components/admin/MediaSelector.vue';
import SaveBar from '@/components/admin/SaveBar.vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { DesignForm, DesignOptions, Entry, ImageField, LayoutSection } from '@/lib/design';
import { warnWhenDirty } from '@/lib/dirty';
import { layoutThumbnails } from '@/lib/layout-thumbnails';
import { attachmentPayload, type CropVariant, type MediaValue } from '@/lib/media';
import { modal } from '@/lib/modals';
import {
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Callout,
    ColorPicker,
    Description,
    Field,
    FieldError,
    Heading,
    Icon,
    Input,
    Label,
    Modal,
    ModalClose,
    ModalTrigger,
    Select,
    SelectOption,
    Separator,
    Switch,
    Text,
    Textarea,
} from '@/components/ui';

const props = defineProps<{
    form: DesignForm;
    options: DesignOptions;
    brand: string;
    year: number;
    can_edit: boolean;
}>();

const form = useForm<DesignForm>(JSON.parse(JSON.stringify(props.form)));
const previewDark = ref(false);

warnWhenDirty(() => form.isDirty && !form.processing);

const SWATCH_SLOTS = ['background', 'primary_bg', 'header_bg', 'text'];
const URL_PLACEHOLDER = 'https://';

const logoFields: { field: ImageField; label: string }[] = [
    { field: 'logo_header', label: 'Header logo' },
    { field: 'logo_header_dark', label: 'Header logo — dark mode' },
    { field: 'logo_footer', label: 'Footer logo' },
    { field: 'logo_footer_dark', label: 'Footer logo — dark mode' },
];

const imageCrops = (label: string): Record<string, CropVariant> => ({ default: { label } });

const sizeSelects: { field: keyof DesignForm; label: string; entries: Entry[] }[] = [
    { field: 'heading_size', label: 'Heading size', entries: props.options.heading_sizes },
    { field: 'body_size', label: 'Body size', entries: props.options.body_sizes },
    { field: 'radius', label: 'Corner radius', entries: props.options.radii },
    { field: 'border_width', label: 'Border width', entries: props.options.border_widths },
    { field: 'button_radius', label: 'Button & input radius', entries: props.options.button_radii },
    { field: 'body_leading', label: 'Line height', entries: props.options.body_leadings },
    { field: 'list_indent', label: 'List indent', entries: props.options.list_indents },
];

const capitalize = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1);
const optionLabel = (field: keyof DesignForm, key: string): string =>
    field === 'button_radius' && key === 'inherit' ? 'Same as corners' : capitalize(key);

const slotGroups = computed(() => {
    const groups = new Map<string, DesignOptions['slots']>();

    for (const slot of props.options.slots) {
        groups.set(slot.group, [...(groups.get(slot.group) ?? []), slot]);
    }

    return [...groups.entries()];
});

function image(field: ImageField) {
    return computed({
        get: () => (form[field] ? [form[field]] : []),
        set: (items: MediaValue[]) => (form[field] = items[0] ?? null),
    });
}

const images = Object.fromEntries(
    (['logo_header', 'logo_header_dark', 'logo_footer', 'logo_footer_dark', 'auth_image'] as ImageField[]).map(
        (field) => [field, image(field)],
    ),
) as Record<ImageField, ReturnType<typeof image>>;

const layoutSections: { section: LayoutSection; field: 'header_layout' | 'footer_layout' | 'auth_layout' }[] = [
    { section: 'header', field: 'header_layout' },
    { section: 'footer', field: 'footer_layout' },
    { section: 'auth', field: 'auth_layout' },
];

const layoutChoices = (section: LayoutSection) => props.options[`${section}_layouts`];
const layoutField = (section: LayoutSection) => layoutSections.find((entry) => entry.section === section)!.field;

const googleFamilies = [...new Set(props.options.fonts.map((font) => font.google).filter(Boolean))];

function fontLink(id: string, families: string[]): void {
    let link = document.getElementById(id) as HTMLLinkElement | null;

    if (!families.length) {
        link?.remove();

        return;
    }

    const href = `https://fonts.googleapis.com/css2?${families.map((family) => `family=${family.replace(/ +/g, '+')}`).join('&')}&display=swap`;

    if (!link) {
        link = document.createElement('link');
        link.id = id;
        link.rel = 'stylesheet';
        document.head.appendChild(link);
    }

    if (link.getAttribute('href') !== href) {
        link.setAttribute('href', href);
    }
}

watchEffect(() => {
    fontLink('design-preview-fonts', googleFamilies);
    fontLink(
        'design-preview-custom-fonts',
        [
            form.heading_font === 'custom' ? form.heading_font_custom.trim() : '',
            form.body_font === 'custom' ? form.body_font_custom.trim() : '',
        ].filter(Boolean),
    );
});

onBeforeUnmount(() => {
    document.getElementById('design-preview-fonts')?.remove();
    document.getElementById('design-preview-custom-fonts')?.remove();
});

const errorFor = (key: string): string | undefined => (form.errors as Record<string, string | undefined>)[key];

function update(): void {
    form.transform((data) => ({
        design: {
            ...data,
            logo_header: data.logo_header ? attachmentPayload(data.logo_header) : null,
            logo_header_dark: data.logo_header_dark ? attachmentPayload(data.logo_header_dark) : null,
            logo_footer: data.logo_footer ? attachmentPayload(data.logo_footer) : null,
            logo_footer_dark: data.logo_footer_dark ? attachmentPayload(data.logo_footer_dark) : null,
            auth_image: data.auth_image ? attachmentPayload(data.auth_image) : null,
        },
    })).put('/admin/settings/design', {
        preserveScroll: true,
        onSuccess: () => form.defaults(),
    });
}
</script>

<template>
    <AdminLayout title="Design">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>Design</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <form class="grid items-start gap-10 md:grid-cols-5" @submit.prevent="update">
            <div :class="['order-2 md:sticky md:top-4 md:col-span-2', can_edit && 'max-md:hidden']">
                <Text class="mb-6">Design the look of your public site — colors, fonts, and shape.</Text>
                <DesignPreview v-model:dark="previewDark" :form="form" :options="options" :brand="brand" :year="year" />
            </div>

            <div class="order-1 space-y-8 md:col-span-3">
                <Select
                    v-model="form.theme"
                    variant="listbox"
                    label="Theme Colors"
                    description="Choose from pre-designed color schemes or create your own custom palette."
                    :error="form.errors.theme"
                >
                    <SelectOption
                        v-for="preset in options.presets"
                        :key="preset.key"
                        :value="preset.key"
                        :label="preset.label"
                    >
                        <span class="flex w-full items-center gap-3">
                            <span class="flex-1">{{ preset.label }}</span>
                            <span class="flex items-center gap-1">
                                <span
                                    v-for="slot in SWATCH_SLOTS"
                                    :key="slot"
                                    class="size-4 rounded-full ring-1 ring-black/30 dark:ring-white/30"
                                    :style="{ backgroundColor: preset.colors[slot] }"
                                />
                            </span>
                        </span>
                    </SelectOption>
                    <SelectOption value="custom" label="Custom">
                        <span class="flex w-full items-center gap-3">
                            <span class="flex-1">Custom</span>
                            <span class="flex items-center gap-1">
                                <span
                                    v-for="slot in SWATCH_SLOTS"
                                    :key="slot"
                                    class="size-4 rounded-full ring-1 ring-black/30 dark:ring-white/30"
                                    :style="{ backgroundColor: form.colors[slot] ?? '#cccccc' }"
                                />
                            </span>
                        </span>
                    </SelectOption>
                </Select>

                <div v-if="form.theme === 'custom'" class="space-y-6">
                    <div v-for="[group, slots] in slotGroups" :key="group" class="space-y-3">
                        <Heading>{{ group }}</Heading>
                        <div class="grid gap-4 sm:grid-cols-2">
                            <ColorPicker
                                v-for="slot in slots"
                                :key="slot.key"
                                v-model="form.colors[slot.key]"
                                :label="slot.label"
                                :clearable="slot.optional"
                                :placeholder="slot.optional ? 'Text color' : undefined"
                                :error="errorFor(`colors.${slot.key}`)"
                            />
                        </div>
                    </div>
                </div>

                <Switch
                    v-model="form.theme_dark"
                    label="Dark mode"
                    description="Serve this theme's dark palette to visitors whose device prefers dark mode."
                    align="left"
                />

                <div v-if="form.theme === 'custom' && form.theme_dark" class="space-y-6">
                    <div v-for="[group, slots] in slotGroups" :key="group" class="space-y-3">
                        <Heading>{{ group }} — Dark mode</Heading>
                        <div class="grid gap-4 sm:grid-cols-2">
                            <ColorPicker
                                v-for="slot in slots"
                                :key="slot.key"
                                v-model="form.colors_dark[slot.key]"
                                :label="slot.label"
                                :clearable="slot.optional"
                                :placeholder="slot.optional ? 'Text color' : undefined"
                                :error="errorFor(`colors_dark.${slot.key}`)"
                            />
                        </div>
                    </div>
                </div>

                <Separator variant="subtle" />

                <div class="space-y-6">
                    <template v-for="slot in ['heading', 'body'] as const" :key="slot">
                        <Select
                            v-model="form[`${slot}_font`]"
                            variant="listbox"
                            searchable
                            :label="slot === 'heading' ? 'Heading font' : 'Body font'"
                            :error="form.errors[`${slot}_font`]"
                        >
                            <SelectOption
                                v-for="font in options.fonts"
                                :key="font.key"
                                :value="font.key"
                                :label="font.label"
                            >
                                <span :style="{ fontFamily: font.stack }">{{ font.label }}</span>
                            </SelectOption>
                            <SelectOption value="custom" label="Custom" />
                        </Select>
                        <Input
                            v-if="form[`${slot}_font`] === 'custom'"
                            v-model="form[`${slot}_font_custom`]"
                            label="Custom Google font"
                            placeholder="Exact Google Fonts family name."
                            :error="form.errors[`${slot}_font_custom`]"
                        />
                    </template>
                </div>

                <div class="grid gap-6 sm:grid-cols-2">
                    <Select
                        v-for="select in sizeSelects"
                        :key="select.field"
                        v-model="form[select.field] as string"
                        variant="listbox"
                        :label="select.label"
                        :error="errorFor(select.field)"
                    >
                        <SelectOption
                            v-for="entry in select.entries"
                            :key="entry.key"
                            :value="entry.key"
                            :label="optionLabel(select.field, entry.key)"
                        />
                    </Select>
                    <Select
                        v-model="form.container"
                        variant="listbox"
                        label="Content width"
                        :error="form.errors.container"
                    >
                        <SelectOption
                            v-for="entry in options.containers"
                            :key="entry.key"
                            :value="entry.key"
                            :label="capitalize(entry.key)"
                        />
                    </Select>
                    <Input
                        v-if="form.container === 'custom'"
                        v-model="form.container_width"
                        type="number"
                        :min="options.limits.container_width.min"
                        :max="options.limits.container_width.max"
                        label="Content width in pixels"
                        :error="form.errors.container_width"
                    />
                    <Input
                        v-model="form.gutter"
                        type="number"
                        :min="options.limits.gutter.min"
                        :max="options.limits.gutter.max"
                        label="Side gutter in pixels"
                        placeholder="24"
                        :error="form.errors.gutter"
                    />
                    <Select
                        v-model="form.block_spacing"
                        variant="listbox"
                        label="Block spacing"
                        :error="form.errors.block_spacing"
                    >
                        <SelectOption
                            v-for="entry in options.block_spacings"
                            :key="entry.key"
                            :value="entry.key"
                            :label="entry.value"
                        />
                    </Select>
                </div>

                <Switch
                    v-model="form.block_space_top"
                    label="Space above the first block"
                    description="Skipped when the page opens with a full-width hero."
                    align="left"
                />

                <Switch
                    v-model="form.page_transitions"
                    label="Page transitions"
                    description="Fade between pages as visitors browse."
                    align="left"
                />

                <Separator variant="subtle" />

                <div class="space-y-6">
                    <Heading>Layout</Heading>

                    <Field>
                        <Label>Header layout</Label>
                        <div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
                            <label
                                v-for="layout in layoutChoices('header')"
                                :key="layout.key"
                                class="group cursor-pointer"
                            >
                                <input
                                    v-model="form.header_layout"
                                    type="radio"
                                    :value="layout.key"
                                    class="peer sr-only"
                                />
                                <div
                                    class="overflow-hidden rounded-lg border-2 border-zinc-200 transition peer-checked:border-zinc-900 hover:border-zinc-400 dark:border-zinc-700 dark:peer-checked:border-zinc-100 dark:hover:border-zinc-500"
                                    v-html="layoutThumbnails.header[layout.key]"
                                />
                                <div
                                    class="mt-1.5 text-center text-xs text-zinc-600 peer-checked:font-semibold peer-checked:text-zinc-900 dark:text-zinc-400 dark:peer-checked:text-zinc-100"
                                >
                                    {{ layout.label }}
                                </div>
                            </label>
                        </div>
                        <FieldError :message="errorFor(layoutField('header'))" />
                    </Field>

                    <div class="grid gap-4 sm:grid-cols-2">
                        <Switch
                            v-model="form.header_transparent"
                            align="left"
                            label="Transparent background"
                            description="Header sits over the page content."
                        />
                        <Switch
                            v-model="form.header_sticky"
                            align="left"
                            label="Sticky header"
                            description="Header stays fixed at the top on scroll."
                        />
                        <Switch
                            v-model="form.header_theme_toggle"
                            align="left"
                            label="Light / dark toggle"
                            description="Show a theme switch in the header. Needs a dark theme."
                        />
                    </div>

                    <div class="grid gap-4 sm:grid-cols-2">
                        <Select
                            v-model="form.header_logo_size"
                            variant="listbox"
                            label="Logo size"
                            :error="form.errors.header_logo_size"
                        >
                            <SelectOption
                                v-for="entry in options.element_sizes"
                                :key="entry.key"
                                :value="entry.key"
                                :label="entry.value"
                            />
                        </Select>
                        <Select
                            v-model="form.header_nav_size"
                            variant="listbox"
                            label="Navigation size"
                            :error="form.errors.header_nav_size"
                        >
                            <SelectOption
                                v-for="entry in options.element_sizes"
                                :key="entry.key"
                                :value="entry.key"
                                :label="entry.value"
                            />
                        </Select>
                        <Input
                            v-model="form.header_logo_height"
                            type="number"
                            :min="options.limits.header_logo_height.min"
                            :max="options.limits.header_logo_height.max"
                            label="Exact logo height in pixels"
                            description="Overrides the logo size."
                            :error="form.errors.header_logo_height"
                        />
                        <Input
                            v-model="form.header_height"
                            type="number"
                            :min="options.limits.header_height.min"
                            :max="options.limits.header_height.max"
                            label="Header height in pixels"
                            description="Leave empty to fit the content."
                            :error="form.errors.header_height"
                        />
                        <Select
                            v-model="form.header_nav_hover"
                            variant="listbox"
                            label="Link hover effect"
                            :error="form.errors.header_nav_hover"
                        >
                            <SelectOption
                                v-for="entry in options.nav_hover_states"
                                :key="entry.key"
                                :value="entry.key"
                                :label="entry.value"
                            />
                        </Select>
                    </div>

                    <Separator variant="subtle" />

                    <Field>
                        <Label>Footer layout</Label>
                        <div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
                            <label
                                v-for="layout in layoutChoices('footer')"
                                :key="layout.key"
                                class="group cursor-pointer"
                            >
                                <input
                                    v-model="form.footer_layout"
                                    type="radio"
                                    :value="layout.key"
                                    class="peer sr-only"
                                />
                                <div
                                    class="overflow-hidden rounded-lg border-2 border-zinc-200 transition peer-checked:border-zinc-900 hover:border-zinc-400 dark:border-zinc-700 dark:peer-checked:border-zinc-100 dark:hover:border-zinc-500"
                                    v-html="layoutThumbnails.footer[layout.key]"
                                />
                                <div
                                    class="mt-1.5 text-center text-xs text-zinc-600 peer-checked:font-semibold peer-checked:text-zinc-900 dark:text-zinc-400 dark:peer-checked:text-zinc-100"
                                >
                                    {{ layout.label }}
                                </div>
                            </label>
                        </div>
                        <FieldError :message="errorFor(layoutField('footer'))" />
                    </Field>

                    <Switch
                        v-model="form.footer_transparent"
                        align="left"
                        label="Transparent background"
                        description="Footer sits over the page content."
                    />

                    <div class="grid gap-4 sm:grid-cols-2">
                        <Input
                            v-model="form.footer_credit"
                            label="Credit"
                            description="Shown next to “Made with Wire Up”."
                            placeholder="Website by …"
                            :error="form.errors.footer_credit"
                        />
                        <Input
                            v-model="form.footer_credit_url"
                            type="url"
                            openable
                            label="Credit link"
                            description="Optional."
                            :placeholder="URL_PLACEHOLDER"
                            :error="form.errors.footer_credit_url"
                        />
                    </div>
                </div>

                <Separator variant="subtle" />

                <div class="space-y-6">
                    <div>
                        <Heading>Logos</Heading>
                        <Text class="mt-1">
                            Add a dark-mode logo to swap it when the dark theme is active. Optional — the main logo is
                            used when none is set.
                        </Text>
                    </div>
                    <MediaSelector
                        v-for="logo in logoFields"
                        :key="logo.field"
                        v-model="images[logo.field].value"
                        :label="logo.label"
                        :types="['image']"
                        :crops="imageCrops(logo.label)"
                        :error="errorFor(logo.field)"
                    />
                </div>

                <Separator variant="subtle" />

                <div class="space-y-6">
                    <Heading>Authentication</Heading>

                    <Field>
                        <Label>Auth page layout</Label>
                        <Description>Applies to the sign-in, register and password pages.</Description>
                        <div class="mt-2 grid grid-cols-2 gap-3 sm:grid-cols-4">
                            <label
                                v-for="layout in layoutChoices('auth')"
                                :key="layout.key"
                                class="group cursor-pointer"
                            >
                                <input
                                    v-model="form.auth_layout"
                                    type="radio"
                                    :value="layout.key"
                                    class="peer sr-only"
                                />
                                <div
                                    class="overflow-hidden rounded-lg border-2 border-zinc-200 transition peer-checked:border-zinc-900 hover:border-zinc-400 dark:border-zinc-700 dark:peer-checked:border-zinc-100 dark:hover:border-zinc-500"
                                    v-html="layoutThumbnails.auth[layout.key]"
                                />
                                <div
                                    class="mt-1.5 text-center text-xs text-zinc-600 peer-checked:font-semibold peer-checked:text-zinc-900 dark:text-zinc-400 dark:peer-checked:text-zinc-100"
                                >
                                    {{ layout.label }}
                                </div>
                            </label>
                        </div>
                        <FieldError :message="errorFor(layoutField('auth'))" />
                    </Field>

                    <template v-if="['split', 'split-card'].includes(form.auth_layout)">
                        <MediaSelector
                            v-model="images.auth_image.value"
                            label="Side image"
                            :types="['image']"
                            :crops="imageCrops('Side image')"
                            :error="form.errors.auth_image"
                        />
                        <Select
                            v-model="form.auth_image_side"
                            variant="listbox"
                            label="Image position"
                            :error="form.errors.auth_image_side"
                        >
                            <SelectOption value="left" label="Left" />
                            <SelectOption value="right" label="Right" />
                        </Select>
                    </template>
                </div>

                <Separator variant="subtle" />

                <div class="space-y-3">
                    <Heading>Custom CSS</Heading>
                    <Text>Add custom CSS rules that apply across the whole site.</Text>
                    <ModalTrigger name="site-custom-css">
                        <Button type="button" icon="code-bracket" variant="filled">{{
                            form.custom_css ? 'Edit custom CSS' : 'Add custom CSS'
                        }}</Button>
                    </ModalTrigger>
                    <FieldError :message="form.errors.custom_css" />
                </div>

                <Modal
                    name="site-custom-css"
                    heading="Custom CSS"
                    description="These rules are added to every page on your site."
                    class="w-full md:max-w-2xl"
                >
                    <div class="grid gap-6">
                        <Callout icon="information-circle">
                            Hooks you can target: every block carries data-block="hero", data-block="collection" and so
                            on, a record page carries data-record="&lt;content type&gt;", a block heading wrapper
                            matches [class*="--wire-heading-size"], and body copy carries .wire-prose. Cards share
                            .wire-card and each kind adds its own: .wire-card--collection, --feature, --testimonial,
                            --pricing, --team, --stat, --search and --media for record photos.
                        </Callout>
                        <Textarea
                            v-model="form.custom_css"
                            :rows="12"
                            class="font-mono text-sm"
                            placeholder=".my-class { color: red; }"
                            :error="form.errors.custom_css"
                        />
                        <div class="flex justify-end">
                            <ModalClose>
                                <Button type="button" variant="primary">Done</Button>
                            </ModalClose>
                        </div>
                    </div>
                </Modal>

                <Modal name="design-preview" heading="Preview" class="w-full md:hidden">
                    <DesignPreview
                        v-model:dark="previewDark"
                        :form="form"
                        :options="options"
                        :brand="brand"
                        :year="year"
                    />
                </Modal>

                <SaveBar v-if="can_edit" sticky :loading="form.processing">
                    <Button type="button" icon="eye" class="md:hidden" @click="modal('design-preview').show()"
                        >Preview</Button
                    >
                </SaveBar>
            </div>
        </form>
    </AdminLayout>
</template>
