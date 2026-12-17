<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { computed, onBeforeUnmount, ref, watchEffect } from 'vue';
import MediaSelector from '@/components/admin/MediaSelector.vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { warnWhenDirty } from '@/lib/dirty';
import { layoutThumbnails } from '@/lib/layout-thumbnails';
import { attachmentPayload, type CropVariant, type MediaValue } from '@/lib/media';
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
    Tooltip,
} from '@/components/ui';

type Palette = Record<string, string | null>;
type ImageField = 'logo_header' | 'logo_header_dark' | 'logo_footer' | 'logo_footer_dark' | 'auth_image';
type NumberField = 'container_width' | 'gutter' | 'header_height' | 'header_logo_height';
type LayoutSection = 'header' | 'footer' | 'auth';

interface DesignForm {
    theme: string;
    colors: Palette;
    theme_dark: boolean;
    colors_dark: Palette;
    heading_font: string;
    body_font: string;
    heading_font_custom: string;
    body_font_custom: string;
    heading_size: string;
    body_size: string;
    body_leading: string;
    list_indent: string;
    radius: string;
    button_radius: string;
    border_width: string;
    container: string;
    container_width: number | null;
    gutter: number | null;
    block_spacing: string;
    block_space_top: boolean;
    page_transitions: boolean;
    header_layout: string;
    header_transparent: boolean;
    header_sticky: boolean;
    header_theme_toggle: boolean;
    header_logo_size: string;
    header_height: number | null;
    header_logo_height: number | null;
    header_nav_size: string;
    header_nav_hover: string;
    footer_layout: string;
    footer_transparent: boolean;
    footer_credit: string;
    footer_credit_url: string;
    auth_layout: string;
    auth_image_side: string;
    custom_css: string;
    logo_header: MediaValue | null;
    logo_header_dark: MediaValue | null;
    logo_footer: MediaValue | null;
    logo_footer_dark: MediaValue | null;
    auth_image: MediaValue | null;
}

interface Entry {
    key: string;
    value: string;
}

interface Options {
    presets: { key: string; label: string; colors: Record<string, string>; colors_dark: Record<string, string> }[];
    slots: { key: string; label: string; group: string; optional: boolean }[];
    fonts: { key: string; label: string; stack: string; google: string }[];
    heading_sizes: Entry[];
    body_sizes: Entry[];
    body_leadings: Entry[];
    list_indents: Entry[];
    radii: Entry[];
    button_radii: Entry[];
    border_widths: Entry[];
    containers: Entry[];
    block_spacings: Entry[];
    element_sizes: Entry[];
    nav_hover_states: Entry[];
    header_layouts: { key: string; label: string }[];
    footer_layouts: { key: string; label: string }[];
    auth_layouts: { key: string; label: string }[];
    limits: Record<NumberField, { min: number; max: number }>;
}

const props = defineProps<{
    form: DesignForm;
    options: Options;
    brand: string;
    year: number;
    can_edit: boolean;
}>();

const form = useForm<DesignForm>(JSON.parse(JSON.stringify(props.form)));
const previewDark = ref(false);

warnWhenDirty(() => form.isDirty && !form.processing);

const SWATCH_SLOTS = ['background', 'primary_bg', 'header_bg', 'text'];
const SOCIAL_ICONS = ['facebook', 'x-twitter', 'instagram'];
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
    const groups = new Map<string, Options['slots']>();

    for (const slot of props.options.slots) {
        groups.set(slot.group, [...(groups.get(slot.group) ?? []), slot]);
    }

    return [...groups.entries()];
});

const presetOf = (key: string) => props.options.presets.find((preset) => preset.key === key);
const valueOf = (entries: Entry[], key: string): string | undefined =>
    entries.find((entry) => entry.key === key)?.value;
const fontStack = (key: string, custom: string): string => {
    if (key === 'custom') {
        return custom.trim() ? `'${custom.trim()}', sans-serif` : 'sans-serif';
    }

    return props.options.fonts.find((font) => font.key === key)?.stack ?? 'sans-serif';
};

const c = computed<Palette>(() => {
    const preset = form.theme !== 'custom' ? presetOf(form.theme) : undefined;

    if (previewDark.value && form.theme_dark) {
        return preset ? preset.colors_dark : form.colors_dark;
    }

    return preset ? preset.colors : form.colors;
});

const headingFont = computed(() => fontStack(form.heading_font, form.heading_font_custom));
const bodyFont = computed(() => fontStack(form.body_font, form.body_font_custom));
const scaled = (value: string | undefined, fallback: string): string =>
    `${(parseFloat(value ?? fallback) * 0.6).toFixed(3)}rem`;
const headingSize = computed(() => scaled(valueOf(props.options.heading_sizes, form.heading_size), '1.5rem'));
const bodySize = computed(() => scaled(valueOf(props.options.body_sizes, form.body_size), '0.875rem'));
const copyrightSize = computed(() => `${(parseFloat(bodySize.value) * 0.75).toFixed(3)}rem`);
const radius = computed(() => valueOf(props.options.radii, form.radius) || '0.5rem');
const borderWidth = computed(() => valueOf(props.options.border_widths, form.border_width) || '1px');
const headerBg = computed(() => (form.header_transparent ? 'transparent' : (c.value.header_bg ?? '')));
const footerBg = computed(() => (form.footer_transparent ? 'transparent' : (c.value.footer_bg ?? '')));
const logoClass = computed(
    () => `${{ sm: 'h-3', md: 'h-4', lg: 'h-6' }[form.header_logo_size] ?? 'h-4'} w-auto object-contain`,
);
const navClass = computed(
    () => ({ sm: 'text-[9px]', md: 'text-[10px]', lg: 'text-[11px]' })[form.header_nav_size] ?? 'text-[10px]',
);
const logoSrc = (logo: MediaValue | null): string | null => {
    if (!logo) {
        return null;
    }

    const crop = logo.crop?.default;
    if (logo.source && crop && crop.crop_w > 0 && crop.crop_h > 0) {
        const area = [crop.crop_w, crop.crop_h, crop.crop_x, crop.crop_y].map(Math.round).join('-');
        const path = logo.source.split('/').map(encodeURIComponent).join('/');

        return `/admin/img/h=160,q=80,fm=png,crop=${area}/${path}`;
    }

    return logo.preview_url ?? logo.thumbnail_url ?? null;
};
const headerLogo = computed(() => logoSrc(form.logo_header));
const footerLogo = computed(() => logoSrc(form.logo_footer));
const showToggle = computed(() => form.header_theme_toggle && form.theme_dark);
const button = (kind: 'primary' | 'secondary' | 'input'): string =>
    `background:${c.value[`${kind}_bg`]}; color:${c.value[`${kind}_text`]}; border:${borderWidth.value} solid ${c.value[`${kind}_border`]}; border-radius:${radius.value}`;
const socialMask = (icon: string): string =>
    `mask-image:url('/images/socials/${icon}-solid.svg'); -webkit-mask-image:url('/images/socials/${icon}-solid.svg')`;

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
            <div class="order-2 md:sticky md:top-4 md:col-span-2">
                <Text class="mb-6">Design the look of your public site — colours, fonts, and shape.</Text>
                <div v-if="form.theme_dark" class="mb-2 flex items-center justify-end gap-1">
                    <Tooltip content="Light preview">
                        <Button
                            type="button"
                            size="sm"
                            variant="subtle"
                            icon="sun"
                            :class="previewDark ? '' : 'text-accent'"
                            @click="previewDark = false"
                        />
                    </Tooltip>
                    <Tooltip content="Dark preview">
                        <Button
                            type="button"
                            size="sm"
                            variant="subtle"
                            icon="moon"
                            :class="previewDark ? 'text-accent' : ''"
                            @click="previewDark = true"
                        />
                    </Tooltip>
                </div>

                <div class="overflow-hidden rounded-xl border border-zinc-200 select-none dark:border-zinc-700">
                    <div class="relative transition-shadow" :class="{ 'shadow-md': form.header_sticky }">
                        <div
                            :class="{
                                'flex items-center justify-between gap-4': ['simple', 'minimal'].includes(
                                    form.header_layout,
                                ),
                                'text-center': form.header_layout === 'centered',
                                'grid grid-cols-3 items-center gap-2': form.header_layout === 'split',
                            }"
                            class="px-4 py-3"
                            :style="{ background: headerBg, color: c.header_text ?? '', fontFamily: headingFont }"
                        >
                            <span
                                class="flex items-center gap-2"
                                :class="{ 'justify-center': form.header_layout === 'centered' }"
                            >
                                <img v-if="headerLogo" :src="headerLogo" :alt="brand" :class="logoClass" />
                                <span v-else class="text-sm font-bold">{{ brand }}</span>
                            </span>

                            <div v-if="form.header_layout === 'minimal'" class="flex items-center gap-1.5">
                                <span
                                    v-for="width in ['w-4', 'w-3', 'w-2']"
                                    :key="width"
                                    class="h-0.5 rounded-full"
                                    :class="width"
                                    :style="{ background: c.header_text ?? '' }"
                                />
                            </div>
                            <template v-else>
                                <div
                                    :class="[
                                        navClass,
                                        {
                                            'flex items-center gap-3': form.header_layout === 'simple',
                                            'mt-2 flex items-center justify-center gap-4':
                                                form.header_layout === 'centered',
                                            'flex items-center justify-center gap-4': form.header_layout === 'split',
                                        },
                                    ]"
                                    :style="{ fontFamily: bodyFont }"
                                >
                                    <span>Home</span>
                                    <span>About</span>
                                    <span v-if="form.header_layout !== 'simple'">Pricing</span>
                                    <template v-if="form.header_layout !== 'split'">
                                        <span v-if="showToggle" class="inline-flex items-center">
                                            <Icon :name="previewDark ? 'sun' : 'moon'" class="size-4" />
                                        </span>
                                        <span class="px-2.5 py-1 font-medium" :style="button('primary')">Sign up</span>
                                    </template>
                                </div>
                                <div v-if="form.header_layout === 'split'" class="flex items-center justify-end gap-2">
                                    <span v-if="showToggle" class="inline-flex items-center">
                                        <Icon :name="previewDark ? 'sun' : 'moon'" class="size-4" />
                                    </span>
                                    <span class="px-2.5 py-1 text-xs font-medium" :style="button('primary')"
                                        >Sign up</span
                                    >
                                </div>
                            </template>
                        </div>
                        <div
                            v-if="form.header_sticky"
                            class="absolute top-1 right-1 rounded bg-zinc-800/70 px-1.5 py-0.5 text-[0.55rem] font-medium text-white"
                        >
                            Sticky
                        </div>
                    </div>

                    <div class="pb-6" :style="{ background: c.background ?? '', color: c.text ?? '' }">
                        <div class="mb-6 px-4 py-6" :style="{ background: c.hero_bg ?? '', color: c.hero_text ?? '' }">
                            <div class="space-y-3 text-center">
                                <h1 class="font-bold" :style="{ fontFamily: headingFont, fontSize: headingSize }">
                                    Build something great
                                </h1>
                                <p
                                    class="mx-auto max-w-xs opacity-90"
                                    :style="{ fontFamily: bodyFont, fontSize: bodySize }"
                                >
                                    A clean starting point for your next project, themed to your brand.
                                </p>
                                <div
                                    class="flex items-center justify-center gap-2 pt-2"
                                    :style="{ fontFamily: bodyFont }"
                                >
                                    <span class="px-2 py-1 text-[10px] font-medium" :style="button('primary')"
                                        >Get started</span
                                    >
                                    <span class="px-2 py-1 text-[10px] font-medium" :style="button('secondary')"
                                        >Learn more</span
                                    >
                                </div>
                                <div
                                    class="mx-auto flex max-w-xs items-center gap-2 pt-2"
                                    :style="{ fontFamily: bodyFont }"
                                >
                                    <span class="flex-1 px-2 py-1 text-left text-[10px]" :style="button('input')"
                                        >name@email.com</span
                                    >
                                    <span class="px-2 py-1 text-[10px] font-medium" :style="button('primary')"
                                        >Subscribe</span
                                    >
                                </div>
                            </div>
                        </div>
                        <div class="grid grid-cols-3 gap-3 px-4">
                            <div
                                v-for="card in 3"
                                :key="card"
                                class="space-y-1.5 p-3 text-left"
                                :style="`background:${c.card_bg}; border:${borderWidth} solid ${c.card_border}; border-radius:${radius}`"
                            >
                                <div
                                    class="text-[0.65rem] font-semibold"
                                    :style="{ color: c.card_text ?? '', fontFamily: headingFont }"
                                >
                                    Card title
                                </div>
                                <div
                                    class="text-[0.6rem] leading-snug"
                                    :style="{ color: c.card_text ?? '', fontFamily: bodyFont }"
                                >
                                    A short supporting line of text.
                                </div>
                            </div>
                        </div>
                    </div>

                    <div :style="{ background: footerBg, color: c.footer_text ?? '', fontFamily: bodyFont }">
                        <template v-if="form.footer_layout === 'simple'">
                            <div class="flex items-start justify-between gap-4 px-4 py-4 text-[10px]">
                                <div class="space-y-2">
                                    <img
                                        v-if="footerLogo"
                                        :src="footerLogo"
                                        :alt="brand"
                                        class="h-4 w-auto object-contain"
                                    />
                                    <span v-else class="text-sm font-semibold">{{ brand }}</span>
                                    <div class="flex items-center gap-2 opacity-70">
                                        <span
                                            v-for="icon in SOCIAL_ICONS"
                                            :key="icon"
                                            class="size-3 bg-current mask-contain mask-center mask-no-repeat"
                                            :style="socialMask(icon)"
                                        />
                                    </div>
                                </div>
                                <div class="flex items-center gap-4 opacity-80">
                                    <span>Services</span>
                                    <span>About</span>
                                    <span>Contact</span>
                                </div>
                            </div>
                        </template>

                        <div
                            v-else-if="form.footer_layout === 'centered'"
                            class="space-y-3 px-4 py-5 text-center text-xs"
                        >
                            <div class="flex justify-center">
                                <img
                                    v-if="footerLogo"
                                    :src="footerLogo"
                                    :alt="brand"
                                    class="h-4 w-auto object-contain"
                                />
                                <span v-else class="font-semibold">{{ brand }}</span>
                            </div>
                            <div class="flex items-center justify-center gap-4 opacity-80">
                                <span>Privacy</span>
                                <span>Terms</span>
                                <span>Contact</span>
                            </div>
                            <div class="flex items-center justify-center gap-2">
                                <span
                                    v-for="icon in SOCIAL_ICONS"
                                    :key="icon"
                                    class="size-3 bg-current mask-contain mask-center mask-no-repeat"
                                    :style="socialMask(icon)"
                                />
                            </div>
                        </div>

                        <div
                            v-else-if="form.footer_layout === 'columns'"
                            class="grid grid-cols-3 gap-4 px-4 py-4 text-[10px]"
                        >
                            <div class="space-y-3">
                                <img
                                    v-if="footerLogo"
                                    :src="footerLogo"
                                    :alt="brand"
                                    class="h-4 w-auto object-contain"
                                />
                                <div v-else class="font-semibold">{{ brand }}</div>
                                <div class="text-[0.65rem] leading-relaxed opacity-60">Building something great.</div>
                                <div class="flex items-center gap-2 opacity-70">
                                    <span
                                        v-for="icon in SOCIAL_ICONS"
                                        :key="icon"
                                        class="size-3 bg-current mask-contain mask-center mask-no-repeat"
                                        :style="socialMask(icon)"
                                    />
                                </div>
                            </div>
                            <div
                                v-for="column in [
                                    { title: 'Product', links: ['Features', 'Pricing', 'Changelog'] },
                                    { title: 'Company', links: ['About', 'Blog', 'Contact'] },
                                ]"
                                :key="column.title"
                                class="space-y-1.5"
                            >
                                <div class="mb-2 border-b border-current/20 pb-1 font-semibold">{{ column.title }}</div>
                                <div v-for="link in column.links" :key="link" class="opacity-70">{{ link }}</div>
                            </div>
                        </div>

                        <div
                            v-if="['simple', 'columns'].includes(form.footer_layout)"
                            :style="{ fontSize: copyrightSize }"
                            class="flex items-center justify-between border-t border-current/10 px-4 py-2.5 opacity-60"
                        >
                            <span>&copy; {{ year }} {{ brand }}, All Rights Reserved</span>
                            <span class="flex gap-3">
                                <span v-if="form.footer_credit">{{ form.footer_credit }}</span>
                                <span>Made with Wire Up</span>
                            </span>
                        </div>
                        <div
                            v-else
                            :style="{ fontSize: copyrightSize }"
                            class="px-4 py-2.5 text-center opacity-60"
                            :class="{ 'border-t border-current/10': form.footer_layout === 'centered' }"
                        >
                            &copy; {{ year }} {{ brand }} &nbsp;|&nbsp;
                            <template v-if="form.footer_credit">{{ form.footer_credit }} &nbsp;|&nbsp; </template>Made
                            with Wire Up
                        </div>
                    </div>
                </div>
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
                                :placeholder="slot.optional ? 'Text colour' : undefined"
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
                                :placeholder="slot.optional ? 'Text colour' : undefined"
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

                <div v-if="can_edit">
                    <Button type="submit" variant="primary" icon="check" :loading="form.processing">Update</Button>
                </div>
            </div>
        </form>
    </AdminLayout>
</template>
