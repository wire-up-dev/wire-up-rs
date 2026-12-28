<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue';
import PreviewFrame from '@/components/admin/PreviewFrame.vue';
import Skeleton from '@/components/admin/Skeleton.vue';
import { Button, Select, SelectOption, Text } from '@/components/ui';
import { postJson, ValidationFailed } from '@/lib/http';
import { holdStill } from '@/lib/still-page';

const props = defineProps<{
    design: Record<string, unknown>;
    hasDark: boolean;
    hasHomepage: boolean;
    saving: boolean;
}>();

interface Frame {
    id: number;
    src: string;
    shown: string;
    ready: boolean;
}

const ADDRESS = '/admin/settings/design/preview';
const PAUSE = 300;
const WIDTHS = { desktop: 1280, phone: 375 };

const pages = [
    ...(props.hasHomepage ? [{ value: 'homepage', label: 'Homepage' }] : []),
    { value: 'sample', label: 'Sample page' },
    { value: 'sign-in', label: 'Sign-in page' },
];

const shown = ref(pages[0].value);
const device = ref<keyof typeof WIDTHS>('desktop');
const dark = ref(false);
const failed = ref(false);
const frames = ref<Frame[]>([]);
const fullSize = ref<string | null>(null);
const box = useTemplateRef<HTMLElement>('box');
const size = ref({ width: 0, height: 0 });

const isDark = computed(() => dark.value && props.hasDark);
const scale = computed(() => Math.min(1, size.value.width / WIDTHS[device.value]));
const frameStyle = computed(() => ({
    width: `${WIDTHS[device.value]}px`,
    height: `${size.value.height / scale.value}px`,
    left: `${(size.value.width - WIDTHS[device.value] * scale.value) / 2}px`,
    transform: `scale(${scale.value})`,
}));

let count = 0;
let timer: ReturnType<typeof setTimeout> | undefined;
let sending = false;
let changed = false;
let waiting = false;

function address(): string {
    count += 1;

    return `${ADDRESS}/${shown.value}?_scheme=${isDark.value ? 'dark' : 'light'}&v=${count}`;
}

function load(): void {
    const src = address();

    frames.value = [
        ...frames.value.filter((frame) => frame.ready),
        { id: count, src, shown: shown.value, ready: false },
    ];
}

async function send(): Promise<boolean> {
    try {
        await postJson(ADDRESS, { design: props.design });
        failed.value = false;

        return true;
    } catch (error) {
        failed.value = !(error instanceof ValidationFailed) && frames.value.length === 0;

        return false;
    }
}

async function refresh(): Promise<void> {
    clearTimeout(timer);

    if (size.value.width === 0) {
        return;
    }
    if (props.saving) {
        waiting = true;

        return;
    }
    if (sending) {
        changed = true;

        return;
    }

    sending = true;
    do {
        changed = false;
        if ((await send()) && !changed) {
            load();
        }
    } while (changed);
    sending = false;
}

function toggleDark(): void {
    dark.value = !dark.value;
}

function loaded(frame: Frame, event: Event): void {
    const element = event.target as HTMLIFrameElement;
    const before = frames.value.find((other) => other.ready && other.shown === frame.shown);
    const top =
        before && box.value?.querySelector<HTMLIFrameElement>(`[data-frame="${before.id}"]`)?.contentWindow?.scrollY;

    holdStill(element, toggleDark);
    element.contentWindow?.scrollTo({ top: top ?? 0, behavior: 'instant' });
    frames.value = frames.value.filter((other) => other.id >= frame.id);
    frames.value.forEach((other) => {
        other.ready ||= other.id === frame.id;
    });
}

async function openFullSize(): Promise<void> {
    if (await send()) {
        fullSize.value = address();
    }
}

defineExpose({ openFullSize, shown });

watch(
    () => JSON.stringify(props.design),
    () => {
        clearTimeout(timer);
        timer = setTimeout(() => void refresh(), PAUSE);
    },
);
watch([shown, isDark], () => void refresh());
watch(
    () => props.saving,
    (saving) => {
        if (!saving && waiting) {
            waiting = false;
            void refresh();
        }
    },
);

let observer: ResizeObserver | undefined;

onMounted(() => {
    observer = new ResizeObserver(([entry]) => {
        const hidden = size.value.width === 0;
        size.value = { width: entry.contentRect.width, height: entry.contentRect.height };

        if (hidden) {
            void refresh();
        }
    });
    observer.observe(box.value!);
});

onBeforeUnmount(() => {
    observer?.disconnect();
    clearTimeout(timer);
});
</script>

<template>
    <div class="space-y-3">
        <div class="flex flex-wrap items-center justify-between gap-2">
            <Select v-model="shown" variant="listbox" size="sm" aria-label="Page to preview" class="w-40">
                <SelectOption v-for="page in pages" :key="page.value" :value="page.value" :label="page.label">{{
                    page.label
                }}</SelectOption>
            </Select>

            <div class="flex items-center gap-1">
                <Button
                    type="button"
                    size="sm"
                    variant="subtle"
                    icon="computer-desktop"
                    square
                    tooltip="Desktop"
                    :aria-pressed="device === 'desktop'"
                    :class="device === 'desktop' ? 'text-accent' : ''"
                    @click="device = 'desktop'"
                />
                <Button
                    type="button"
                    size="sm"
                    variant="subtle"
                    icon="device-phone-mobile"
                    square
                    tooltip="Phone"
                    :aria-pressed="device === 'phone'"
                    :class="device === 'phone' ? 'text-accent' : ''"
                    @click="device = 'phone'"
                />
                <Button
                    v-if="hasDark"
                    type="button"
                    size="sm"
                    variant="subtle"
                    :icon="dark ? 'sun' : 'moon'"
                    square
                    :tooltip="dark ? 'Light preview' : 'Dark preview'"
                    @click="toggleDark"
                />
                <Button
                    type="button"
                    size="sm"
                    variant="subtle"
                    icon="arrows-pointing-out"
                    square
                    tooltip="Full size"
                    @click="openFullSize"
                />
            </div>
        </div>

        <div
            ref="box"
            :class="[
                'relative overflow-hidden rounded-xl border border-zinc-200 bg-white dark:border-white/10 dark:bg-zinc-900',
                device === 'phone' ? 'h-[min(70dvh,44rem)]' : 'aspect-square',
            ]"
            data-design-preview
        >
            <Text v-if="failed" class="p-6">The preview could not be loaded. Change a setting to try again.</Text>
            <Skeleton v-else-if="!frames.some((frame) => frame.ready)" class="absolute inset-0 rounded-none" />
            <iframe
                v-for="frame in frames"
                :key="frame.id"
                :src="frame.src"
                title="Preview of your site"
                tabindex="-1"
                :aria-hidden="!frame.ready"
                :data-frame="frame.id"
                :data-ready="frame.ready"
                :class="['absolute top-0 origin-top-left scheme-light', !frame.ready && 'invisible']"
                :style="frameStyle"
                @load="loaded(frame, $event)"
            ></iframe>
        </div>

        <PreviewFrame v-if="fullSize" :src="fullSize" title="Design preview" still @close="fullSize = null" />
    </div>
</template>
