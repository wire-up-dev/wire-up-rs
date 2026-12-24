<script setup lang="ts">
import { computed } from 'vue';
import { Button, Icon } from '@/components/ui';
import type { DesignForm, DesignOptions, Entry, Palette } from '@/lib/design';
import type { MediaValue } from '@/lib/media';

const props = defineProps<{ form: DesignForm; options: DesignOptions; brand: string; year: number }>();

const dark = defineModel<boolean>('dark', { required: true });

const SOCIAL_ICONS = ['facebook', 'x-twitter', 'instagram'];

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
    const preset = props.form.theme !== 'custom' ? presetOf(props.form.theme) : undefined;

    if (dark.value && props.form.theme_dark) {
        return preset ? preset.colors_dark : props.form.colors_dark;
    }

    return preset ? preset.colors : props.form.colors;
});

const headingFont = computed(() => fontStack(props.form.heading_font, props.form.heading_font_custom));
const bodyFont = computed(() => fontStack(props.form.body_font, props.form.body_font_custom));
const scaled = (value: string | undefined, fallback: string): string =>
    `${(parseFloat(value ?? fallback) * 0.6).toFixed(3)}rem`;
const headingSize = computed(() => scaled(valueOf(props.options.heading_sizes, props.form.heading_size), '1.5rem'));
const bodySize = computed(() => scaled(valueOf(props.options.body_sizes, props.form.body_size), '0.875rem'));
const copyrightSize = computed(() => `${(parseFloat(bodySize.value) * 0.75).toFixed(3)}rem`);
const radius = computed(() => valueOf(props.options.radii, props.form.radius) || '0.5rem');
const borderWidth = computed(() => valueOf(props.options.border_widths, props.form.border_width) || '1px');
const headerBg = computed(() => (props.form.header_transparent ? 'transparent' : (c.value.header_bg ?? '')));
const footerBg = computed(() => (props.form.footer_transparent ? 'transparent' : (c.value.footer_bg ?? '')));
const logoClass = computed(
    () => `${{ sm: 'h-3', md: 'h-4', lg: 'h-6' }[props.form.header_logo_size] ?? 'h-4'} w-auto object-contain`,
);
const navClass = computed(
    () => ({ sm: 'text-[9px]', md: 'text-[10px]', lg: 'text-[11px]' })[props.form.header_nav_size] ?? 'text-[10px]',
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
const headerLogo = computed(() => logoSrc(props.form.logo_header));
const footerLogo = computed(() => logoSrc(props.form.logo_footer));
const showToggle = computed(() => props.form.header_theme_toggle && props.form.theme_dark);
const button = (kind: 'primary' | 'secondary' | 'input'): string =>
    `background:${c.value[`${kind}_bg`]}; color:${c.value[`${kind}_text`]}; border:${borderWidth.value} solid ${c.value[`${kind}_border`]}; border-radius:${radius.value}`;
const socialMask = (icon: string): string =>
    `mask-image:url('/images/socials/${icon}-solid.svg'); -webkit-mask-image:url('/images/socials/${icon}-solid.svg')`;
</script>

<template>
    <div>
        <div v-if="form.theme_dark" class="mb-2 flex items-center justify-end gap-1">
            <Button
                type="button"
                size="sm"
                variant="subtle"
                icon="sun"
                tooltip="Light preview"
                :class="dark ? '' : 'text-accent'"
                @click="dark = false"
            />
            <Button
                type="button"
                size="sm"
                variant="subtle"
                icon="moon"
                tooltip="Dark preview"
                :class="dark ? 'text-accent' : ''"
                @click="dark = true"
            />
        </div>

        <div class="overflow-hidden rounded-xl border border-zinc-200 select-none dark:border-zinc-700">
            <div class="relative transition-shadow" :class="{ 'shadow-md': form.header_sticky }">
                <div
                    :class="{
                        'flex items-center justify-between gap-4': ['simple', 'minimal'].includes(form.header_layout),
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
                                    'mt-2 flex items-center justify-center gap-4': form.header_layout === 'centered',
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
                                    <Icon :name="dark ? 'sun' : 'moon'" class="size-4" />
                                </span>
                                <span class="px-2.5 py-1 font-medium" :style="button('primary')">Sign up</span>
                            </template>
                        </div>
                        <div v-if="form.header_layout === 'split'" class="flex items-center justify-end gap-2">
                            <span v-if="showToggle" class="inline-flex items-center">
                                <Icon :name="dark ? 'sun' : 'moon'" class="size-4" />
                            </span>
                            <span class="px-2.5 py-1 text-xs font-medium" :style="button('primary')">Sign up</span>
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
                        <p class="font-bold" :style="{ fontFamily: headingFont, fontSize: headingSize }">
                            Build something great
                        </p>
                        <p class="mx-auto max-w-xs opacity-90" :style="{ fontFamily: bodyFont, fontSize: bodySize }">
                            A clean starting point for your next project, themed to your brand.
                        </p>
                        <div class="flex items-center justify-center gap-2 pt-2" :style="{ fontFamily: bodyFont }">
                            <span class="px-2 py-1 text-[10px] font-medium" :style="button('primary')"
                                >Get started</span
                            >
                            <span class="px-2 py-1 text-[10px] font-medium" :style="button('secondary')"
                                >Learn more</span
                            >
                        </div>
                        <div class="mx-auto flex max-w-xs items-center gap-2 pt-2" :style="{ fontFamily: bodyFont }">
                            <span class="flex-1 px-2 py-1 text-left text-[10px]" :style="button('input')"
                                >name@email.com</span
                            >
                            <span class="px-2 py-1 text-[10px] font-medium" :style="button('primary')">Subscribe</span>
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
                            <img v-if="footerLogo" :src="footerLogo" :alt="brand" class="h-4 w-auto object-contain" />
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

                <div v-else-if="form.footer_layout === 'centered'" class="space-y-3 px-4 py-5 text-center text-xs">
                    <div class="flex justify-center">
                        <img v-if="footerLogo" :src="footerLogo" :alt="brand" class="h-4 w-auto object-contain" />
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

                <div v-else-if="form.footer_layout === 'columns'" class="grid grid-cols-3 gap-4 px-4 py-4 text-[10px]">
                    <div class="space-y-3">
                        <img v-if="footerLogo" :src="footerLogo" :alt="brand" class="h-4 w-auto object-contain" />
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
                    <template v-if="form.footer_credit">{{ form.footer_credit }} &nbsp;|&nbsp; </template>Made with Wire
                    Up
                </div>
            </div>
        </div>
    </div>
</template>
