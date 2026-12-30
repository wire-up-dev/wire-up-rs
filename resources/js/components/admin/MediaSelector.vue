<script setup lang="ts">
import { VueDraggable } from 'vue-draggable-plus';
import { usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import ReorderHandle from '@/components/admin/ReorderHandle.vue';
import MediaCropper from '@/components/admin/MediaCropper.vue';
import LanguageButton from '@/components/admin/LanguageButton.vue';
import {
    Button,
    Card,
    Description,
    FieldError,
    Heading,
    Icon,
    Input,
    Label,
    Modal,
    Spacer,
    Subheading,
    Text,
} from '@/components/ui';
import {
    defaultCrops,
    readableDuration,
    selectMedia,
    toMediaValue,
    type CropValues,
    type CropVariant,
    type MediaKind,
    type MediaValue,
} from '@/lib/media';
import { languageName } from '@/lib/languages';

const props = withDefaults(
    defineProps<{
        label?: string;
        note?: string;
        help?: string;
        error?: string;
        types?: MediaKind[];
        multiple?: boolean;
        max?: number;
        withCaption?: boolean;
        private?: boolean;
        crops?: Record<string, CropVariant>;
        locale?: string;
        localized?: Record<string, MediaValue[]>;
    }>(),
    { types: () => [], max: 30, crops: () => defaultCrops },
);

const emit = defineEmits<{ 'change-locale': [] }>();

const items = defineModel<MediaValue[]>({ required: true });

const page = usePage<{ default_locale: string }>();
const inherited = computed(() => {
    const source = page.props.default_locale;
    const shown = (props.localized?.[source] ?? []).filter((item) => props.private || !item.is_private);

    return props.locale && props.locale !== source && shown.length > 0
        ? { language: languageName(source), items: shown }
        : null;
});

const cropping = ref<{ index: number; item: MediaValue } | null>(null);
const removing = ref<number | null>(null);

const limit = computed(() => (props.multiple ? props.max : 1));
const primary = computed(() => Object.values(props.crops)[0] ?? null);
const attachLabel = computed(() => {
    const kind = props.types.length === 1 ? props.types[0] : null;
    const nouns: Record<MediaKind, [string, string]> = {
        image: ['Image', 'Images'],
        video: ['Video', 'Videos'],
        audio: ['Audio', 'Audios'],
        document: ['File', 'Files'],
    };

    return kind ? `Attach ${nouns[kind][props.multiple ? 1 : 0]}` : 'Attach media';
});
const removeName = computed(() =>
    removing.value === null ? null : (items.value[removing.value]?.filename ?? 'this item'),
);

function isCroppable(item: MediaValue): boolean {
    return item.type === 'image' && item.mime_type !== 'image/svg+xml';
}

function extension(item: MediaValue): string {
    const name = item.filename ?? '';

    return name.includes('.') ? (name.split('.').pop() ?? '').toUpperCase() : '';
}

function nameParts(item: MediaValue): [string, string] {
    const name = item.filename ?? 'Untitled media';

    return name.length > 16 ? [name.slice(0, -7), name.slice(-7)] : [name, ''];
}

function aspect(item: MediaValue): string {
    return item.type === 'image' && primary.value?.w && primary.value.h
        ? `${primary.value.w} / ${primary.value.h}`
        : item.type === 'image'
          ? '16 / 9'
          : '1 / 1';
}

async function open(replace: number | null = null): Promise<void> {
    const current = replace === null ? items.value : items.value.slice(replace, replace + 1);
    const chosen = await selectMedia({
        types: props.types,
        max: replace === null ? limit.value : 1,
        selected: current,
        private: props.private,
    });

    if (chosen === null) {
        return;
    }

    const previous = new Map(items.value.map((item) => [item.id, item]));
    const values = chosen.map((item) => toMediaValue(item, previous.get(item.id)));

    if (replace !== null && props.multiple) {
        const next = [...items.value];
        const replacement = values[0];

        if (replacement) {
            next[replace] = replacement;
        }
        items.value = next;

        return;
    }

    items.value = values.slice(0, limit.value);
}

function setCaption(index: number, caption: string): void {
    items.value = items.value.map((item, position) => {
        if (position !== index) {
            return item;
        }

        const { caption: _previous, ...metadata } = item.metadata;
        const text = caption.trim();

        return { ...item, metadata: text === '' ? metadata : { ...metadata, caption: text } };
    });
}

function applyCrops(crops: Record<string, CropValues>): void {
    const target = cropping.value;

    if (!target) {
        return;
    }

    items.value = items.value.map((item, position) =>
        position === target.index ? { ...item, crop: { ...item.crop, ...crops } } : item,
    );
}

function remove(): void {
    if (removing.value !== null) {
        items.value = items.value.filter((_, position) => position !== removing.value);
    }

    removing.value = null;
}
</script>

<template>
    <div>
        <div class="mb-3 flex flex-col md:flex-row md:items-center md:justify-between">
            <div class="flex items-center gap-3">
                <Label v-if="label">{{ label }}</Label>
                <LanguageButton v-if="locale" :locale="locale" @change="emit('change-locale')" />
            </div>
            <Subheading v-if="note">{{ note }}</Subheading>
        </div>

        <Card size="sm">
            <div v-if="items.length === 0" class="flex flex-col gap-4 md:flex-row md:items-center md:justify-between">
                <Button variant="filled" class="shrink-0" @click="open()">{{ attachLabel }}</Button>
                <div v-if="inherited" class="flex min-w-0 grow items-center gap-3" data-inherited-media>
                    <img
                        v-if="inherited.items[0]?.preview_url"
                        :src="inherited.items[0].preview_url"
                        alt=""
                        class="size-14 shrink-0 rounded-lg border border-zinc-200 object-cover dark:border-white/10"
                    />
                    <div class="min-w-0 space-y-1">
                        <Heading>From {{ inherited.language }}</Heading>
                        <Subheading class="truncate">{{
                            inherited.items.length === 1
                                ? (inherited.items[0]?.filename ?? 'Untitled media')
                                : `${inherited.items.length} items`
                        }}</Subheading>
                    </div>
                </div>
                <div v-else class="grow space-y-1">
                    <Heading>No media selected</Heading>
                    <Subheading>{{
                        multiple
                            ? `Choose up to ${max} items from the media library.`
                            : 'Choose one item from the media library.'
                    }}</Subheading>
                </div>
            </div>

            <template v-else>
                <VueDraggable
                    v-model="items"
                    handle="[data-media-handle]"
                    data-reorder-list
                    :animation="150"
                    :disabled="!multiple"
                    class="@container grid grid-cols-1 gap-3"
                >
                    <div
                        v-for="(item, index) in items"
                        :key="`${item.id}-${index}`"
                        class="flex flex-col gap-4 rounded-xl border border-zinc-200 bg-zinc-50/80 p-3 @xs:flex-row @xs:items-start dark:border-white/10 dark:bg-white/5"
                    >
                        <div class="flex flex-col items-center gap-3 @xs:shrink-0 @[22rem]:flex-row">
                            <ReorderHandle
                                data-media-handle
                                v-if="multiple"
                                v-model="items"
                                :index="index"
                                :name="item.filename ?? 'media'"
                                ><Icon name="chevron-up-down" class="size-6"
                            /></ReorderHandle>

                            <button
                                type="button"
                                title="Change"
                                :style="{ aspectRatio: aspect(item) }"
                                class="group relative h-32 w-full shrink-0 overflow-hidden rounded-lg border border-black/80 bg-black/80 @xs:w-32 @lg:w-40 dark:border-white/10 dark:bg-white/80"
                                @click="open(index)"
                            >
                                <img
                                    v-if="item.preview_url"
                                    :src="item.preview_url"
                                    :alt="item.alt_text || item.filename || ''"
                                    class="size-full object-contain"
                                />
                                <span
                                    v-else
                                    class="flex size-full flex-col items-center justify-center gap-1 text-zinc-400 dark:text-zinc-500"
                                >
                                    <Icon :name="item.icon" class="size-8" />
                                    <span v-if="extension(item)" class="text-xs font-semibold uppercase">{{
                                        extension(item)
                                    }}</span>
                                </span>
                                <span
                                    class="pointer-events-none absolute inset-0 flex items-center justify-center bg-black/50 opacity-0 transition-opacity group-hover:opacity-100"
                                >
                                    <Icon name="arrows-right-left" class="size-6 text-white" />
                                </span>
                            </button>
                        </div>

                        <div class="flex min-w-0 flex-1 flex-col gap-3 @lg:flex-row @lg:items-start @lg:gap-4">
                            <div class="min-w-0 space-y-0.5 @lg:flex-1 @lg:pt-3">
                                <Heading class="flex max-w-11/12 overflow-hidden" :title="item.filename ?? ''">
                                    <span class="min-w-0 truncate">{{ nameParts(item)[0] }}</span>
                                    <span v-if="nameParts(item)[1]" class="shrink-0 whitespace-nowrap">{{
                                        nameParts(item)[1]
                                    }}</span>
                                </Heading>
                                <Text v-if="item.width && item.height" size="sm" variant="subtle"
                                    >Original: {{ item.width }} × {{ item.height }}</Text
                                >
                                <Text v-if="item.duration" size="sm" variant="subtle"
                                    >Duration: {{ readableDuration(item.duration) }}</Text
                                >
                                <template v-if="isCroppable(item)">
                                    <template v-for="(variant, key) in crops" :key="key">
                                        <Text
                                            v-if="item.crop[key]?.crop_w && item.crop[key]?.crop_h"
                                            size="sm"
                                            variant="subtle"
                                            >{{ variant.label }}: {{ item.crop[key]?.crop_w }} ×
                                            {{ item.crop[key]?.crop_h }}</Text
                                        >
                                    </template>
                                </template>
                                <div v-if="withCaption" class="pt-2">
                                    <Input
                                        size="sm"
                                        :model-value="item.metadata.caption ?? ''"
                                        placeholder="Add a caption"
                                        @blur="setCaption(index, ($event.target as HTMLInputElement).value)"
                                    />
                                </div>
                            </div>

                            <div class="flex gap-1 @lg:shrink-0">
                                <Button
                                    variant="filled"
                                    icon="arrows-right-left"
                                    square
                                    tooltip="Change"
                                    :aria-label="`Change ${item.filename ?? 'media'}`"
                                    @click="open(index)"
                                />
                                <Button
                                    v-if="isCroppable(item)"
                                    variant="filled"
                                    icon="scissors"
                                    square
                                    tooltip="Crop"
                                    :aria-label="`Crop ${item.filename ?? 'media'}`"
                                    @click="cropping = { index, item }"
                                />
                                <Button
                                    variant="filled"
                                    icon="x-mark"
                                    square
                                    tooltip="Remove"
                                    :aria-label="`Remove ${item.filename ?? 'media'}`"
                                    @click="removing = index"
                                />
                            </div>
                        </div>
                    </div>
                </VueDraggable>

                <Button v-if="multiple && items.length < max" variant="filled" class="mt-4" @click="open()"
                    >Add more media</Button
                >
            </template>
        </Card>

        <Description v-if="help" class="mt-1">{{ help }}</Description>
        <FieldError :message="error" />

        <MediaCropper :item="cropping?.item ?? null" :crops="crops" @apply="applyCrops" @close="cropping = null" />

        <Modal
            label="Remove media?"
            :open="removing !== null"
            class="sm:min-w-sm"
            @update:open="(value) => !value && (removing = null)"
        >
            <div class="space-y-6">
                <div>
                    <Heading size="lg">Remove media?</Heading>
                    <Text class="mt-2"
                        >"{{ removeName }}" will be removed from this field. This does not delete it from the media
                        library.</Text
                    >
                </div>
                <div class="flex gap-2">
                    <Spacer />
                    <Button variant="ghost" @click="removing = null">Cancel</Button>
                    <Button variant="danger" @click="remove">Remove</Button>
                </div>
            </div>
        </Modal>
    </div>
</template>
