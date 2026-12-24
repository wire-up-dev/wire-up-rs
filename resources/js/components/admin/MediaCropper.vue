<script setup lang="ts">
import type Cropper from 'cropperjs';
import { computed, nextTick, ref, watch } from 'vue';
import { Button, Heading, Modal, Text } from '@/components/ui';
import type { CropValues, CropVariant, MediaValue } from '@/lib/media';

const props = defineProps<{
    item: MediaValue | null;
    crops: Record<string, CropVariant>;
}>();

const emit = defineEmits<{ apply: [crops: Record<string, CropValues>]; close: [] }>();

interface Variant {
    key: string;
    label: string;
    w: number | null;
    h: number | null;
    ratio: number | null;
    q: number;
    fm: string;
}

const image = ref<HTMLImageElement | null>(null);
const active = ref<string | null>(null);
const pending = ref<Record<string, CropValues>>({});
const dims = ref({ w: 0, h: 0 });
let cropper: Cropper | null = null;

const open = computed({
    get: () => props.item !== null,
    set: (value: boolean) => {
        if (!value) {
            close();
        }
    },
});

const variants = computed<Variant[]>(() =>
    Object.entries(props.crops).map(([key, crop]) => ({
        key,
        label: crop.label,
        w: crop.w ?? null,
        h: crop.h ?? null,
        ratio: crop.ratio ?? (crop.w && crop.h ? crop.w / crop.h : null),
        q: crop.q ?? 80,
        fm: crop.fm ?? 'jpg',
    })),
);
const current = computed(() => variants.value.find((variant) => variant.key === active.value) ?? null);
const ratioLabel = computed(() => (current.value?.ratio ? current.value.ratio.toFixed(2) : '—'));

watch(
    () => props.item,
    (item) => {
        teardown();

        if (!item) {
            return;
        }

        pending.value = { ...item.crop };
        active.value = variants.value[0]?.key ?? null;
        dims.value = { w: 0, h: 0 };
        void nextTick(mount);
    },
);

async function mount(): Promise<void> {
    await nextTick();

    if (!image.value) {
        return;
    }

    const { default: CropperClass } = await import('cropperjs');

    teardown();
    cropper = new CropperClass(image.value);

    const canvas = cropper.getCropperCanvas();
    const naturalWidth = Number(props.item?.width) || 0;
    const naturalHeight = Number(props.item?.height) || 0;

    if (canvas) {
        const width = canvas.parentElement?.clientWidth || canvas.clientWidth;
        const fitHeight = naturalWidth && naturalHeight && width ? (width * naturalHeight) / naturalWidth : 600;

        canvas.style.width = '100%';
        canvas.style.height = `${Math.min(Math.round(fitHeight), 600)}px`;
    }

    const selection = cropper.getCropperSelection();

    if (selection) {
        selection.initialCoverage = 0.8;
        selection.addEventListener('change', () => window.requestAnimationFrame(updateDims));
    }

    const cropperImage = cropper.getCropperImage();

    await cropperImage?.$ready();
    cropperImage?.$center('contain');
    await new Promise((resolve) => window.requestAnimationFrame(resolve));
    applyVariant();
}

function teardown(): void {
    cropper?.destroy();
    cropper = null;
}

function close(): void {
    teardown();
    emit('close');
}

function switchTo(key: string): void {
    if (key === active.value) {
        return;
    }

    capture();
    active.value = key;
    applyVariant();
}

function applyVariant(): void {
    const selection = cropper?.getCropperSelection();

    if (!selection) {
        return;
    }

    if (current.value?.ratio) {
        selection.aspectRatio = current.value.ratio;
    }

    const saved = active.value ? pending.value[active.value] : undefined;

    if (!restoreSelection(saved) && !centerSelection()) {
        selection.$reset();
    }

    updateDims();
}

function rects(): { image: DOMRect; canvas: DOMRect } | null {
    const cropperImage = cropper?.getCropperImage();
    const canvas = cropper?.getCropperCanvas();

    if (!cropperImage || !canvas) {
        return null;
    }

    const imageRect = cropperImage.getBoundingClientRect();

    return imageRect.width && imageRect.height ? { image: imageRect, canvas: canvas.getBoundingClientRect() } : null;
}

function centerSelection(): boolean {
    const selection = cropper?.getCropperSelection();
    const bounds = rects();

    if (!selection || !bounds) {
        return false;
    }

    const imageAspect = bounds.image.width / bounds.image.height;
    const ratio = current.value?.ratio || imageAspect;
    const width = ratio >= imageAspect ? bounds.image.width : bounds.image.height * ratio;
    const height = ratio >= imageAspect ? bounds.image.width / ratio : bounds.image.height;

    selection.$change(
        bounds.image.left - bounds.canvas.left + (bounds.image.width - width) / 2,
        bounds.image.top - bounds.canvas.top + (bounds.image.height - height) / 2,
        width,
        height,
    );

    return true;
}

function restoreSelection(saved: CropValues | undefined): boolean {
    const selection = cropper?.getCropperSelection();
    const bounds = rects();
    const naturalWidth = Number(props.item?.width) || 0;
    const naturalHeight = Number(props.item?.height) || 0;

    if (!selection || !bounds || !naturalWidth || !naturalHeight || !saved?.crop_w || !saved.crop_h) {
        return false;
    }

    const scaleX = bounds.image.width / naturalWidth;
    const scaleY = bounds.image.height / naturalHeight;

    selection.$change(
        bounds.image.left - bounds.canvas.left + saved.crop_x * scaleX,
        bounds.image.top - bounds.canvas.top + saved.crop_y * scaleY,
        saved.crop_w * scaleX,
        saved.crop_h * scaleY,
    );

    return true;
}

function computeCrop(): CropValues | null {
    const selection = cropper?.getCropperSelection();
    const bounds = rects();
    const variant = current.value;

    if (!selection || !bounds || !variant) {
        return null;
    }

    const selectionRect = selection.getBoundingClientRect();
    const naturalWidth = Number(props.item?.width) || bounds.image.width;
    const naturalHeight = Number(props.item?.height) || bounds.image.height;
    const clamp = (value: number, max: number) => Math.max(0, Math.min(Math.round(value), max));

    const cropX = clamp(((selectionRect.left - bounds.image.left) / bounds.image.width) * naturalWidth, naturalWidth);
    const cropY = clamp(((selectionRect.top - bounds.image.top) / bounds.image.height) * naturalHeight, naturalHeight);
    const cropW = clamp((selectionRect.width / bounds.image.width) * naturalWidth, naturalWidth - cropX);
    const cropH = clamp((selectionRect.height / bounds.image.height) * naturalHeight, naturalHeight - cropY);

    if (cropW <= 0 || cropH <= 0) {
        return null;
    }

    return {
        crop_w: cropW,
        crop_h: cropH,
        crop_x: cropX,
        crop_y: cropY,
        w: variant.w,
        h: variant.h,
        q: variant.q,
        fm: variant.fm,
    };
}

function updateDims(): void {
    const crop = computeCrop();

    if (crop) {
        dims.value = { w: crop.crop_w, h: crop.crop_h };
    }
}

function capture(): void {
    const crop = computeCrop();

    if (crop && active.value) {
        pending.value = { ...pending.value, [active.value]: crop };
    }
}

function apply(): void {
    capture();
    emit('apply', { ...pending.value });
    close();
}
</script>

<template>
    <Modal label="Edit image crop" v-model:open="open" class="w-[calc(100vw-2rem)] max-w-5xl sm:w-[calc(100vw-4rem)]">
        <div class="flex max-h-[85vh] flex-col gap-4">
            <Heading size="lg">Edit image crop</Heading>

            <div
                v-if="variants.length > 1"
                class="flex items-center gap-1 border-b border-zinc-200 dark:border-white/10"
            >
                <button
                    v-for="variant in variants"
                    :key="variant.key"
                    type="button"
                    :class="[
                        '-mb-px border-b-2 px-3 py-2 text-sm font-medium transition-colors',
                        variant.key === active
                            ? 'border-zinc-900 text-zinc-900 dark:border-white dark:text-white'
                            : 'border-transparent text-zinc-500 hover:text-zinc-800 dark:text-zinc-300 dark:hover:text-zinc-200',
                    ]"
                    @click="switchTo(variant.key)"
                >
                    {{ variant.label }}
                </button>
            </div>

            <div class="w-full overflow-hidden rounded-lg bg-black/10 dark:bg-black/30">
                <img v-if="item" ref="image" :src="item.crop_url ?? item.url" alt="" class="block w-full" />
            </div>

            <div class="flex items-center justify-between gap-2">
                <Button variant="primary" @click="apply">Update</Button>
                <div class="text-right leading-tight">
                    <Text variant="subtle">{{ dims.w }} × {{ dims.h }}</Text>
                    <Text size="xs" variant="subtle">Ratio: {{ ratioLabel }}</Text>
                </div>
            </div>
        </div>
    </Modal>
</template>
