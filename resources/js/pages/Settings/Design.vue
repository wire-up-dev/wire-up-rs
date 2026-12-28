<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { computed, onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue';
import DesignPreview from '@/components/admin/DesignPreview.vue';
import MediaSelector from '@/components/admin/MediaSelector.vue';
import SaveBar from '@/components/admin/SaveBar.vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { DesignForm, DesignOptions, Entry, ImageField, LayoutSection } from '@/lib/design';
import { warnWhenDirty } from '@/lib/dirty';
import { layoutThumbnails } from '@/lib/layout-thumbnails';
import { attachmentPayload, type CropVariant, type MediaValue } from '@/lib/media';
import {
    Accordion,
    AccordionContent,
    AccordionHeading,
    AccordionItem,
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
    Switch,
    Text,
    Textarea,
} from '@/components/ui';

const props = defineProps<{
    form: DesignForm;
    options: DesignOptions;
    has_homepage: boolean;
    can_edit: boolean;
}>();

const form = useForm<DesignForm>(JSON.parse(JSON.stringify(props.form)));
const preview = useTemplateRef<InstanceType<typeof DesignPreview>>('preview');

warnWhenDirty(() => form.isDirty && !form.processing);

const SWATCH_SLOTS = ['background', 'primary_bg', 'header_bg', 'text'];
const URL_PLACEHOLDER = 'https://';

const sections = {
    colors: ['theme', 'colors'],
    type: ['heading_', 'body_', 'radius', 'border_', 'button_', 'list_', 'container', 'gutter', 'block_', 'page_'],
    header: ['header_', 'logo_header'],
    footer: ['footer_', 'logo_footer'],
    'sign-in': ['auth_'],
    css: ['custom_css'],
};

type Section = keyof typeof sections;

const open = ref<string[]>(['colors']);

const DARK_LOGO_HELP = 'Optional. Used instead of the main logo while the dark theme is active.';

const logos = {
    header: [
        { field: 'logo_header', label: 'Header logo' },
        { field: 'logo_header_dark', label: 'Header logo — dark mode', help: DARK_LOGO_HELP },
    ],
    footer: [
        { field: 'logo_footer', label: 'Footer logo' },
        { field: 'logo_footer_dark', label: 'Footer logo — dark mode', help: DARK_LOGO_HELP },
    ],
} satisfies Record<string, { field: ImageField; label: string; help?: string }[]>;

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

onMounted(() => {
    const link = document.createElement('link');
    link.id = 'design-font-names';
    link.rel = 'stylesheet';
    link.href = `https://fonts.googleapis.com/css2?${googleFamilies.map((family) => `family=${family.replace(/ +/g, '+')}`).join('&')}&display=swap`;
    document.head.appendChild(link);
});

onBeforeUnmount(() => document.getElementById('design-font-names')?.remove());

const errorFor = (key: string): string | undefined => (form.errors as Record<string, string | undefined>)[key];

function payload(data: DesignForm): Record<string, unknown> {
    const picked = (image: MediaValue | null) => (image ? attachmentPayload(image) : null);

    return {
        ...data,
        logo_header: picked(data.logo_header),
        logo_header_dark: picked(data.logo_header_dark),
        logo_footer: picked(data.logo_footer),
        logo_footer_dark: picked(data.logo_footer_dark),
        auth_image: picked(data.auth_image),
    };
}

function update(): void {
    form.transform((data) => ({ design: payload(data) })).put('/admin/settings/design', {
        preserveScroll: true,
        onSuccess: () => form.defaults(),
        onError: showErrors,
    });
}

function showErrors(errors: Record<string, string>): void {
    const wrong = (Object.keys(sections) as Section[]).filter((section) =>
        Object.keys(errors).some((field) => sections[section].some((start) => field.startsWith(start))),
    );
    open.value = [...new Set([...open.value, ...wrong])];
}

let before: string | null = null;

watch(open, (now, last) => {
    if (!preview.value) {
        return;
    }

    const opened = now.filter((section) => !last.includes(section));

    if (opened.includes('sign-in') && preview.value.shown !== 'sign-in') {
        before = preview.value.shown;
        preview.value.shown = 'sign-in';
    } else if (before && (opened.length > 0 || !now.includes('sign-in'))) {
        if (preview.value.shown === 'sign-in') {
            preview.value.shown = before;
        }
        before = null;
    }
});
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
                <DesignPreview
                    ref="preview"
                    :design="payload(form.data())"
                    :has-dark="form.theme_dark"
                    :has-homepage="has_homepage"
                    :saving="form.processing"
                />
            </div>

            <div class="order-1 space-y-8 md:col-span-3">
                <Accordion v-model="open">
                    <AccordionItem value="colors">
                        <AccordionHeading class="text-base">Colors</AccordionHeading>
                        <AccordionContent class="mt-5 mb-3 space-y-8 pt-0">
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
                        </AccordionContent>
                    </AccordionItem>
                    <AccordionItem value="type">
                        <AccordionHeading class="text-base">Type and spacing</AccordionHeading>
                        <AccordionContent class="mt-5 mb-3 space-y-8 pt-0">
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
                        </AccordionContent>
                    </AccordionItem>
                    <AccordionItem value="header">
                        <AccordionHeading class="text-base">Header</AccordionHeading>
                        <AccordionContent class="mt-5 mb-3 space-y-6 pt-0">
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

                            <MediaSelector
                                v-for="logo in logos.header"
                                :key="logo.field"
                                v-model="images[logo.field].value"
                                :label="logo.label"
                                :help="logo.help"
                                :types="['image']"
                                :crops="imageCrops(logo.label)"
                                :error="errorFor(logo.field)"
                            />
                        </AccordionContent>
                    </AccordionItem>
                    <AccordionItem value="footer">
                        <AccordionHeading class="text-base">Footer</AccordionHeading>
                        <AccordionContent class="mt-5 mb-3 space-y-6 pt-0">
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

                            <MediaSelector
                                v-for="logo in logos.footer"
                                :key="logo.field"
                                v-model="images[logo.field].value"
                                :label="logo.label"
                                :help="logo.help"
                                :types="['image']"
                                :crops="imageCrops(logo.label)"
                                :error="errorFor(logo.field)"
                            />
                        </AccordionContent>
                    </AccordionItem>
                    <AccordionItem value="sign-in">
                        <AccordionHeading class="text-base">Sign-in page</AccordionHeading>
                        <AccordionContent class="mt-5 mb-3 space-y-6 pt-0">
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
                        </AccordionContent>
                    </AccordionItem>
                    <AccordionItem value="css">
                        <AccordionHeading class="text-base">Custom CSS</AccordionHeading>
                        <AccordionContent class="mt-5 mb-3 space-y-3 pt-0">
                            <Text>Add custom CSS rules that apply across the whole site.</Text>
                            <ModalTrigger name="site-custom-css">
                                <Button type="button" icon="code-bracket" variant="filled">{{
                                    form.custom_css ? 'Edit custom CSS' : 'Add custom CSS'
                                }}</Button>
                            </ModalTrigger>
                            <FieldError :message="form.errors.custom_css" />
                        </AccordionContent>
                    </AccordionItem>
                </Accordion>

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

                <SaveBar v-if="can_edit" sticky :loading="form.processing">
                    <Button type="button" icon="eye" class="md:hidden" @click="preview?.openFullSize()">Preview</Button>
                </SaveBar>
            </div>
        </form>
    </AdminLayout>
</template>
