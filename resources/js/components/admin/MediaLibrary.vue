<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import {
    Badge,
    Button,
    Dropdown,
    Heading,
    Icon,
    Input,
    Menu,
    MenuItem,
    MenuRadio,
    MenuRadioGroup,
    MenuSeparator,
    Modal,
    Spacer,
    Switch,
    Text,
} from '@/components/ui';
import EmptyState from '@/components/admin/EmptyState.vue';
import PexelsBrowser from '@/components/admin/PexelsBrowser.vue';
import { analyzeFile, fileMd5 } from '@/lib/file-analysis';
import { getJson, postJson, sendJson, uploadForm, ValidationFailed } from '@/lib/http';
import {
    closeMediaLibrary,
    kindLabels,
    mediaLibrary,
    needsDescription,
    readableDuration,
    readableSize,
    type MediaItem,
    type MediaKind,
} from '@/lib/media';
import { clearFailures, toast } from '@/lib/toast';
import { useClock } from '@/lib/clock';

const clock = useClock();

interface LibraryPage {
    items: MediaItem[];
    has_more: boolean;
    limits: { image: number; video: number };
    pexels: boolean;
}

interface Usage {
    id: number;
    filename: string | null;
    labels: string[];
}

const allKinds: MediaKind[] = ['image', 'video', 'audio', 'document'];
const pluralLabels: Record<MediaKind, string> = {
    audio: 'Audios',
    document: 'Documents',
    image: 'Images',
    video: 'Videos',
};

const items = ref<MediaItem[]>([]);
const selected = ref<MediaItem[]>([]);
const loaded = ref(false);
const loading = ref(false);
const hasMore = ref(false);
const limits = ref({ image: 10240, video: 307200 });
const pexelsConfigured = ref(false);
const pexelsMode = ref(false);
const panel = ref<HTMLElement | null>(null);
const search = ref('');
const typeFilter = ref('');
const usage = ref('');
const uploading = ref(false);
const progress = ref(0);
const dragging = ref(false);
const fileInput = ref<HTMLInputElement | null>(null);
const sentinel = ref<HTMLElement | null>(null);

const lastIndex = ref<number | null>(null);
const hoverIndex = ref<number | null>(null);
const shiftPressed = ref(false);

const editing = ref(false);
const altText = ref('');
const makePrivate = ref(false);
const editError = ref('');
const saving = ref(false);

const confirmingDelete = ref(false);
const blocked = ref<Usage[]>([]);
const checkingUsage = ref(false);
const deleting = ref(false);

const open = computed({
    get: () => mediaLibrary.open,
    set: (value: boolean) => {
        if (!value) {
            closeMediaLibrary();
        }
    },
});

const singleKind = computed<MediaKind | null>(() =>
    mediaLibrary.types.length === 1 ? (mediaLibrary.types[0] ?? null) : null,
);
const filterKinds = computed(() => (mediaLibrary.types.length > 0 ? mediaLibrary.types : allKinds));
const acceptsVideo = computed(() => mediaLibrary.types.length === 0 || mediaLibrary.types.includes('video'));
const maxBytes = computed(() => (acceptsVideo.value ? limits.value.video : limits.value.image) * 1024);
const dropzoneText = computed(() =>
    acceptsVideo.value
        ? `Images up to ${readableSize(limits.value.image * 1024)}, videos up to ${readableSize(limits.value.video * 1024)}`
        : `JPG, PNG, GIF up to ${readableSize(limits.value.image * 1024)}`,
);
const accept = computed(() => {
    if (mediaLibrary.types.length === 0 || mediaLibrary.types.includes('document')) {
        return undefined;
    }

    return mediaLibrary.types.map((kind) => `${kind}/*`).join(',');
});
const showFilters = computed(() => singleKind.value === null || mediaLibrary.gallery);
const hasFilters = computed(() => (singleKind.value === null && typeFilter.value !== '') || usage.value !== '');
const first = computed(() => selected.value[0] ?? null);
const pexelsKinds = computed(() =>
    (['image', 'video'] as const).filter(
        (kind) => mediaLibrary.types.length === 0 || mediaLibrary.types.includes(kind),
    ),
);
const deletableCount = computed(() => selected.value.length - blocked.value.length);

function resetFilters() {
    typeFilter.value = singleKind.value ?? '';
    usage.value = '';
}

function libraryUrl(offset: number): string {
    const query = new URLSearchParams({ offset: String(offset) });

    if (search.value.trim() !== '') {
        query.set('search', search.value.trim());
    }
    if (typeFilter.value !== '') {
        query.set('type', typeFilter.value);
    }
    if (usage.value !== '') {
        query.set('usage', usage.value);
    }
    if (mediaLibrary.types.length > 0) {
        query.set('types', mediaLibrary.types.join(','));
    }

    return `/admin/media?${query.toString()}`;
}

let requestId = 0;

async function load(more = false) {
    const id = ++requestId;
    loading.value = true;
    clearFailures('media');

    try {
        const page = await getJson<LibraryPage>(libraryUrl(more ? items.value.length : 0));

        if (id !== requestId) {
            return;
        }

        items.value = more ? [...items.value, ...page.items] : page.items;
        hasMore.value = page.has_more;
        limits.value = page.limits;
        pexelsConfigured.value = page.pexels;
        loaded.value = true;
    } catch {
        if (id === requestId) {
            toast({ variant: 'danger', text: 'The media library could not be loaded.', about: 'media' });
        }
    } finally {
        if (id === requestId) {
            loading.value = false;
        }
    }
}

function reload() {
    lastIndex.value = null;
    void load();
}

let searchTimer: ReturnType<typeof setTimeout> | undefined;

watch(search, () => {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(reload, 300);
});
watch([typeFilter, usage], reload);

watch(
    () => mediaLibrary.open,
    (isOpen) => {
        if (!isOpen) {
            return;
        }

        selected.value = [...mediaLibrary.selected];
        pexelsMode.value = false;
        search.value = '';
        items.value = [];
        loaded.value = false;
        resetFilters();
        clearTimeout(searchTimer);
        reload();
    },
);

function pexelsImported(media: MediaItem) {
    pexelsMode.value = false;
    search.value = '';
    resetFilters();
    reload();
    add(media, false);
}

function isSelected(id: number): boolean {
    return selected.value.some((item) => item.id === id);
}

function add(item: MediaItem, toggle = true) {
    if (isSelected(item.id)) {
        if (toggle) {
            selected.value = selected.value.filter((entry) => entry.id !== item.id);
        }

        return;
    }

    if (mediaLibrary.max === 1) {
        selected.value = [item];

        return;
    }

    if (selected.value.length < mediaLibrary.max) {
        selected.value = [...selected.value, item];
    }
}

function addRange(range: MediaItem[]) {
    if (mediaLibrary.max === 1) {
        const last = range[range.length - 1];

        if (last) {
            add(last);
        }

        return;
    }

    const next = [...selected.value];

    for (const item of range) {
        if (next.length >= mediaLibrary.max) {
            break;
        }
        if (!next.some((entry) => entry.id === item.id)) {
            next.push(item);
        }
    }

    selected.value = next;
}

function choose(item: MediaItem, index: number, event: MouseEvent) {
    if (event.shiftKey && lastIndex.value !== null) {
        const start = Math.min(lastIndex.value, index);
        const end = Math.max(lastIndex.value, index);

        addRange(items.value.slice(start, end + 1));
    } else {
        add(item);
    }

    lastIndex.value = index;
}

function inRange(index: number): boolean {
    if (!shiftPressed.value || lastIndex.value === null || hoverIndex.value === null) {
        return false;
    }

    return index >= Math.min(lastIndex.value, hoverIndex.value) && index <= Math.max(lastIndex.value, hoverIndex.value);
}

function selectAllShown() {
    addRange(items.value);
}

function insert() {
    closeMediaLibrary([...selected.value]);
}

function reportFailed(failed: string[]) {
    toast({
        variant: 'danger',
        about: 'upload',
        heading: failed.length > 1 ? `${failed.length} uploads failed` : 'Upload failed',
        text: failed.join('\n'),
    });
}

async function upload(files: FileList | File[]) {
    const list = Array.from(files);

    if (list.length === 0 || uploading.value) {
        return;
    }

    uploading.value = true;
    clearFailures('upload');
    progress.value = 0;
    const uploaded: MediaItem[] = [];
    const failed: string[] = [];
    const fail = (name: string, reason: string) => failed.push(`"${name}" wasn’t uploaded. ${reason}`);

    for (const [index, file] of list.entries()) {
        if (file.size > maxBytes.value) {
            fail(file.name, `It is ${readableSize(file.size)}, and the limit is ${readableSize(maxBytes.value)}.`);
            continue;
        }

        try {
            const existing = await getJson<{ media: MediaItem | null }>(
                `/admin/media/lookup?etag=${await fileMd5(file)}`,
            );

            if (existing.media) {
                add(existing.media, false);
                continue;
            }

            const analysis = await analyzeFile(file);
            const form = new FormData();

            form.append('file', file);
            if (mediaLibrary.types.length > 0) {
                form.append('types', mediaLibrary.types.join(','));
            }
            if (mediaLibrary.private) {
                form.append('private', 'true');
            }
            for (const key of ['width', 'height', 'duration'] as const) {
                const value = analysis[key];

                if (value) {
                    form.append(key, String(value));
                }
            }
            if (analysis.thumbnail) {
                form.append(
                    'thumbnail',
                    analysis.thumbnail,
                    analysis.thumbnail.type === 'image/png' ? 'thumbnail.png' : 'thumbnail.jpg',
                );
            }

            const response = await uploadForm<{ media: MediaItem }>('/admin/media', form, (fraction) => {
                progress.value = Math.min(99, Math.floor(((index + fraction) / list.length) * 100));
            });

            uploaded.push(response.media);
        } catch (error) {
            fail(
                file.name,
                error instanceof ValidationFailed
                    ? (error.errors.file ?? error.message)
                    : 'Try a smaller file or a different format.',
            );
        }
    }

    uploading.value = false;
    progress.value = 0;

    if (failed.length > 0) {
        reportFailed(failed);
    }

    if (uploaded.length > 0) {
        for (const item of uploaded) {
            add(item, false);
        }
        reload();
    }
}

function pick(event: Event) {
    const input = event.target as HTMLInputElement;

    if (input.files) {
        void upload(input.files);
    }
    input.value = '';
}

watch(
    () => mediaLibrary.pendingFiles,
    (files) => {
        if (files.length > 0) {
            mediaLibrary.pendingFiles = [];
            void upload(files);
        }
    },
);

function drop(event: DragEvent) {
    dragging.value = false;

    if (event.dataTransfer?.files) {
        void upload(event.dataTransfer.files);
    }
}

function startEdit() {
    if (!first.value) {
        return;
    }

    altText.value = first.value.alt_text ?? '';
    makePrivate.value = first.value.is_private;
    editError.value = '';
    editing.value = true;
}

function replaceItem(item: MediaItem) {
    selected.value = selected.value.map((entry) => (entry.id === item.id ? item : entry));
    items.value = items.value.map((entry) => (entry.id === item.id ? item : entry));
}

async function saveEdit() {
    if (!first.value) {
        return;
    }

    saving.value = true;
    editError.value = '';

    try {
        const response = await sendJson<{ media: MediaItem }>('PUT', `/admin/media/${first.value.id}`, {
            alt_text: altText.value,
            private: makePrivate.value,
        });

        replaceItem(response.media);
        editing.value = false;
    } catch (error) {
        editError.value =
            error instanceof ValidationFailed
                ? (error.errors.alt_text ?? error.message)
                : 'The file could not be saved.';
    } finally {
        saving.value = false;
    }
}

function download() {
    window.location.href = `/admin/media/download?ids=${selected.value.map((item) => item.id).join(',')}`;
}

async function confirmDelete() {
    blocked.value = [];
    checkingUsage.value = true;
    clearFailures('media-delete');
    confirmingDelete.value = true;

    try {
        const response = await postJson<{ blocked: Usage[] }>('/admin/media/usages', {
            ids: selected.value.map((item) => item.id),
        });

        blocked.value = response.blocked;
    } catch {
        confirmingDelete.value = false;
        toast({ variant: 'danger', text: 'The files could not be checked.', about: 'media-delete' });
    } finally {
        checkingUsage.value = false;
    }
}

async function destroy() {
    deleting.value = true;
    clearFailures('media-delete');

    try {
        const response = await postJson<{ deleted: number[]; blocked: MediaItem[] }>('/admin/media/delete', {
            ids: selected.value.map((item) => item.id),
        });

        selected.value = response.blocked;
        confirmingDelete.value = false;

        if (response.blocked.length > 0) {
            toast({
                variant: 'warning',
                heading: 'Media in use',
                text:
                    response.blocked.length > 1
                        ? `${response.blocked.length} files couldn’t be deleted because they’re still in use.`
                        : `"${response.blocked[0]?.filename ?? ''}" couldn’t be deleted because it’s still in use.`,
                duration: 8000,
            });
        }

        reload();
    } catch {
        toast({ variant: 'danger', text: 'The files could not be deleted.', about: 'media-delete' });
    } finally {
        deleting.value = false;
    }
}

function trackShift(event: KeyboardEvent) {
    if (event.key === 'Shift') {
        shiftPressed.value = event.type === 'keydown';
    }
}

let observer: IntersectionObserver | null = null;

watch(sentinel, (element, previous) => {
    if (previous) {
        observer?.unobserve(previous);
    }
    if (element) {
        observer?.observe(element);
    }
});

onMounted(() => {
    window.addEventListener('keydown', trackShift);
    window.addEventListener('keyup', trackShift);
    observer = new IntersectionObserver(
        (entries) => {
            if (entries.some((entry) => entry.isIntersecting) && hasMore.value && !loading.value) {
                void load(true);
            }
        },
        { rootMargin: '100px' },
    );
    void nextTick(() => {
        if (sentinel.value) {
            observer?.observe(sentinel.value);
        }
    });
});

onBeforeUnmount(() => {
    window.removeEventListener('keydown', trackShift);
    window.removeEventListener('keyup', trackShift);
    observer?.disconnect();
    clearTimeout(searchTimer);
});
</script>

<template>
    <Modal
        v-model:open="open"
        label="Media library"
        :closable="false"
        :dismissible="false"
        class="w-[calc(100vw-2rem)] max-w-7xl sm:w-[calc(100vw-4rem)]"
    >
        <PexelsBrowser v-if="pexelsMode" :kinds="pexelsKinds" @close="pexelsMode = false" @imported="pexelsImported" />
        <div v-else class="grid gap-6 md:grid-cols-7">
            <div class="md:col-span-5">
                <div class="mb-6 flex flex-col justify-between gap-4 md:flex-row md:items-center md:gap-6">
                    <div class="flex flex-wrap items-center gap-3">
                        <Heading class="me-1 text-lg">Media library</Heading>
                        <Dropdown v-if="showFilters">
                            <template #trigger>
                                <Button icon="funnel" icon-variant="outline" class="shrink-0">Filter</Button>
                            </template>
                            <Menu>
                                <MenuRadioGroup v-if="singleKind === null" v-model="typeFilter" heading="Type">
                                    <MenuRadio value="">All</MenuRadio>
                                    <MenuRadio v-for="kind in filterKinds" :key="kind" :value="kind">{{
                                        pluralLabels[kind]
                                    }}</MenuRadio>
                                </MenuRadioGroup>
                                <template v-if="mediaLibrary.gallery">
                                    <MenuSeparator v-if="singleKind === null" />
                                    <MenuRadioGroup v-model="usage" heading="Usage">
                                        <MenuRadio value="">All</MenuRadio>
                                        <MenuRadio value="used">In use</MenuRadio>
                                        <MenuRadio value="unused">Not used</MenuRadio>
                                    </MenuRadioGroup>
                                </template>
                                <template v-if="hasFilters">
                                    <MenuSeparator />
                                    <MenuItem icon="x-mark" @select="resetFilters">Clear filters</MenuItem>
                                </template>
                            </Menu>
                        </Dropdown>
                        <Badge
                            v-if="singleKind === null && typeFilter !== ''"
                            as="button"
                            size="sm"
                            icon="x-mark"
                            @click="typeFilter = ''"
                            >{{ pluralLabels[typeFilter as MediaKind] }}</Badge
                        >
                        <Badge v-if="usage !== ''" as="button" size="sm" icon="x-mark" @click="usage = ''">{{
                            usage === 'used' ? 'In use' : 'Not used'
                        }}</Badge>
                    </div>
                    <div class="flex items-center gap-3">
                        <Input
                            v-model="search"
                            aria-label="Search media"
                            icon="magnifying-glass"
                            placeholder="Search..."
                            clearable
                            class="w-full sm:shrink-0 md:w-52"
                        />
                        <Button
                            v-if="pexelsConfigured && pexelsKinds.length > 0"
                            square
                            variant="filled"
                            tooltip="Search in Pexels"
                            aria-label="Search in Pexels"
                            @click="pexelsMode = true"
                        >
                            <svg viewBox="0 0 48 48" class="size-4.5" aria-hidden="true">
                                <path
                                    fill="#05A081"
                                    d="M8 0h32a8 8 0 0 1 8 8v32a8 8 0 0 1-8 8H8a8 8 0 0 1-8-8V8a8 8 0 0 1 8-8Z"
                                />
                                <path
                                    fill="#fff"
                                    d="M18 13h9a8.5 8.5 0 0 1 0 17h-4.5v5H18V13Zm4.5 4v9H27a4.5 4.5 0 1 0 0-9h-4.5Z"
                                />
                            </svg>
                        </Button>
                    </div>
                </div>

                <label
                    :data-dragging="dragging || undefined"
                    :class="[
                        'group/dropzone relative flex w-full items-center justify-center rounded-lg border border-dashed p-4 ps-4 pe-6 transition-colors sm:ps-5 sm:pe-8',
                        dragging
                            ? 'border-zinc-300 bg-zinc-100 dark:border-white/20 dark:bg-white/15'
                            : 'border-zinc-200 bg-zinc-50 dark:border-white/10 dark:bg-white/10',
                    ]"
                    @dragover.prevent="dragging = true"
                    @dragleave.prevent="dragging = false"
                    @drop.prevent="drop"
                >
                    <input
                        ref="fileInput"
                        type="file"
                        multiple
                        class="sr-only"
                        :accept="accept"
                        :disabled="uploading"
                        @change="pick"
                    />
                    <Icon
                        name="cloud-arrow-up"
                        variant="solid"
                        :class="
                            dragging
                                ? 'me-4 text-zinc-800 transition dark:text-white'
                                : 'me-4 text-zinc-400 transition group-hover/dropzone:text-zinc-800 dark:text-white/60 dark:group-hover/dropzone:text-white'
                        "
                    />
                    <div class="flex flex-col gap-1">
                        <div class="text-sm font-medium text-zinc-800 dark:text-white">
                            <span class="pointer-coarse:hidden">Drop files or click to browse</span>
                            <span class="hidden pointer-coarse:inline">Choose files</span>
                        </div>
                        <div class="relative text-xs text-zinc-500 dark:text-white/70">
                            <div v-if="uploading" class="absolute inset-x-0 top-0 flex items-center gap-3">
                                <div class="h-1 flex-1 rounded-full bg-zinc-200 dark:bg-white/10">
                                    <div
                                        class="h-full rounded-full bg-zinc-500 dark:bg-white"
                                        :style="{ width: `${progress}%` }"
                                    />
                                </div>
                                <div class="font-medium text-zinc-500 tabular-nums dark:text-white/70">
                                    {{ progress }}%
                                </div>
                            </div>
                            <span :class="uploading && 'opacity-0'">{{ dropzoneText }}</span>
                        </div>
                    </div>
                </label>

                <div
                    :class="[
                        'mt-6 grid min-h-100 grid-cols-2 content-start gap-4 overflow-y-auto overscroll-contain p-2 select-none md:h-[calc(100vh-22rem)] md:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5',
                        loading && loaded && 'opacity-60',
                    ]"
                    @mouseleave="hoverIndex = null"
                >
                    <template v-if="!loaded">
                        <div
                            v-for="index in 10"
                            :key="`skeleton-${index}`"
                            class="aspect-square animate-pulse rounded-sm bg-zinc-100 dark:bg-white/5"
                        />
                    </template>

                    <button
                        v-for="(item, index) in items"
                        :key="item.id"
                        type="button"
                        class="relative cursor-pointer rounded-lg text-left"
                        :aria-pressed="isSelected(item.id)"
                        @click="choose(item, index, $event)"
                        @mouseenter="hoverIndex = index"
                    >
                        <div
                            :class="[
                                'flex aspect-square w-full items-center justify-center overflow-hidden rounded-sm border border-zinc-200 bg-black/10 transition dark:border-white/20 dark:bg-white/5',
                                isSelected(item.id) &&
                                    'scale-95 opacity-60 outline-3 outline-offset-3 outline-sky-500 dark:outline-sky-600',
                                inRange(index) &&
                                    'opacity-60 outline-4 outline-offset-2 outline-sky-400/40 dark:outline-sky-700/50',
                            ]"
                        >
                            <img
                                v-if="item.preview_url"
                                :src="item.preview_url"
                                :alt="item.alt_text || item.filename || ''"
                                class="size-full object-contain"
                                loading="lazy"
                            />
                            <Text v-else size="sm" variant="subtle" class="px-2 text-center break-all">{{
                                item.filename
                            }}</Text>
                        </div>
                        <span
                            v-if="item.is_private"
                            class="absolute top-2 right-2 rounded-full bg-black/60 p-1"
                            title="Private"
                        >
                            <Icon name="lock-closed" class="size-4 text-white" />
                        </span>
                        <span
                            v-if="needsDescription(item)"
                            class="absolute top-2 left-2 rounded-full bg-black/60 p-1"
                            title="No description"
                        >
                            <Icon name="exclamation-circle" class="size-4 text-white" />
                        </span>
                        <span
                            v-if="item.icon !== 'photo'"
                            class="absolute right-2 bottom-2 rounded-full bg-black/60 p-1"
                        >
                            <Icon :name="item.icon" class="size-4 text-white" />
                        </span>
                    </button>

                    <EmptyState
                        v-if="loaded && items.length === 0"
                        class="col-span-full"
                        icon="photo"
                        :heading="usage === 'unused' ? 'Every file is in use' : 'No media found'"
                        :text="
                            usage === 'unused' || search !== '' || typeFilter !== ''
                                ? undefined
                                : 'Files you upload appear here.'
                        "
                    />

                    <div v-if="hasMore" ref="sentinel" class="col-span-full h-px" />
                </div>
            </div>

            <div
                ref="panel"
                class="relative flex h-full scroll-mt-6 flex-col gap-4 md:col-span-2 md:border-l md:border-zinc-200 md:pl-6 md:dark:border-zinc-700"
            >
                <template v-if="first">
                    <div class="relative">
                        <div
                            v-for="(item, index) in selected.slice(1, 3).reverse()"
                            :key="`stack-${item.id}`"
                            class="absolute inset-0 rounded-sm border border-zinc-300 bg-zinc-100 shadow-lg dark:border-zinc-800 dark:bg-zinc-700"
                            :style="{ transform: `rotate(${(index % 2 === 0 ? 1 : -1) * (index + 2)}deg) scale(0.95)` }"
                        />
                        <div
                            class="relative overflow-hidden rounded-sm border border-zinc-300 bg-zinc-100 dark:border-zinc-800 dark:bg-zinc-700"
                        >
                            <video
                                v-if="first.type === 'video' && !first.is_private"
                                :key="`video-${first.id}`"
                                :src="first.url"
                                :poster="first.preview_url ?? undefined"
                                class="aspect-video w-full bg-black object-contain"
                                controls
                                muted
                                playsinline
                            />
                            <div v-else class="relative flex aspect-video w-full items-center justify-center">
                                <img
                                    v-if="first.preview_url"
                                    :src="first.preview_url"
                                    :alt="first.alt_text || first.filename || ''"
                                    class="size-full object-contain"
                                />
                                <Icon v-else :name="first.icon" class="size-10 text-zinc-400" />
                            </div>
                            <audio
                                v-if="first.type === 'audio' && !first.is_private"
                                :key="`audio-${first.id}`"
                                :src="first.url"
                                preload="none"
                                controls
                                class="w-full"
                            />
                        </div>
                    </div>

                    <div class="mt-4 grow space-y-6">
                        <template v-if="selected.length === 1">
                            <div>
                                <Heading size="lg" class="truncate" :title="first.filename ?? ''">{{
                                    first.alt_text || first.filename
                                }}</Heading>
                                <Text v-if="first.size !== null">{{ readableSize(first.size) }}</Text>
                                <Text v-if="needsDescription(first)">No description</Text>
                            </div>

                            <div class="flex gap-2 max-md:hidden">
                                <Button icon="pencil-square" square tooltip="Edit" @click="startEdit" />
                                <Button icon="arrow-down-tray" square tooltip="Download" @click="download" />
                                <Button icon="trash" square tooltip="Delete" @click="confirmDelete" />
                            </div>

                            <div>
                                <Heading>Information</Heading>
                                <dl class="mt-2 divide-y divide-zinc-200 text-xs dark:divide-zinc-700">
                                    <div class="flex items-center justify-between py-2">
                                        <dt class="text-zinc-500 dark:text-zinc-300">Type</dt>
                                        <dd class="text-zinc-700 dark:text-zinc-300">{{ kindLabels[first.type] }}</dd>
                                    </div>
                                    <div v-if="first.is_private" class="flex items-center justify-between py-2">
                                        <dt class="text-zinc-500 dark:text-zinc-300">Access</dt>
                                        <dd class="text-zinc-700 dark:text-zinc-300">Private</dd>
                                    </div>
                                    <div
                                        v-if="first.type === 'image' && first.width && first.height"
                                        class="flex items-center justify-between py-2"
                                    >
                                        <dt class="text-zinc-500 dark:text-zinc-300">Dimensions</dt>
                                        <dd class="text-zinc-700 dark:text-zinc-300">
                                            {{ first.width }} x {{ first.height }}
                                        </dd>
                                    </div>
                                    <div v-if="first.duration" class="flex items-center justify-between py-2">
                                        <dt class="text-zinc-500 dark:text-zinc-300">Duration</dt>
                                        <dd class="text-zinc-700 dark:text-zinc-300">
                                            {{ readableDuration(first.duration) }}
                                        </dd>
                                    </div>
                                    <div class="flex items-center justify-between py-2">
                                        <dt class="text-zinc-500 dark:text-zinc-300">Uploaded at</dt>
                                        <dd class="text-zinc-700 dark:text-zinc-300">
                                            {{ clock.dateTime(first.created_at) }}
                                        </dd>
                                    </div>
                                    <div v-if="first.credit" class="flex items-center justify-between gap-2 py-2">
                                        <dt class="shrink-0 text-zinc-500 dark:text-zinc-300">Credit</dt>
                                        <dd class="truncate">
                                            <a
                                                :href="first.credit.url || 'https://www.pexels.com'"
                                                target="_blank"
                                                rel="noopener noreferrer"
                                                class="text-zinc-500 underline hover:no-underline dark:text-zinc-300"
                                                >Photo by {{ first.credit.name }} on Pexels</a
                                            >
                                        </dd>
                                    </div>
                                </dl>
                            </div>
                        </template>

                        <template v-else>
                            <Heading size="lg" class="truncate">{{ selected.length }} items selected</Heading>
                            <div class="flex gap-2 max-md:hidden">
                                <Button icon="x-mark" square tooltip="Clear" @click="selected = []" />
                                <Button icon="arrow-down-tray" square tooltip="Download" @click="download" />
                                <Button icon="trash" square tooltip="Delete" @click="confirmDelete" />
                            </div>
                        </template>
                    </div>
                </template>

                <div v-else class="grow">
                    <Heading size="lg" class="max-md:hidden">{{
                        mediaLibrary.max > 1 ? 'No files selected' : 'No file selected'
                    }}</Heading>
                    <div class="mt-6 space-y-3 max-md:hidden">
                        <Text size="sm" variant="strong">How to select</Text>
                        <dl class="grid grid-cols-[auto_1fr] items-center gap-x-4 gap-y-3 text-sm">
                            <dt>
                                <kbd
                                    class="rounded-md border border-zinc-200 px-1.5 py-0.5 font-mono text-xs dark:border-zinc-700"
                                    >Click</kbd
                                >
                            </dt>
                            <dd class="text-zinc-500 dark:text-zinc-300">
                                {{ mediaLibrary.max > 1 ? 'Add or remove a file' : 'Select a file' }}
                            </dd>
                            <template v-if="mediaLibrary.max > 1">
                                <dt class="flex items-center gap-1">
                                    <kbd
                                        class="rounded-md border border-zinc-200 px-1.5 py-0.5 font-mono text-xs dark:border-zinc-700"
                                        >Shift</kbd
                                    >
                                    <span class="text-zinc-500 dark:text-zinc-400">+</span>
                                    <kbd
                                        class="rounded-md border border-zinc-200 px-1.5 py-0.5 font-mono text-xs dark:border-zinc-700"
                                        >Click</kbd
                                    >
                                </dt>
                                <dd class="text-zinc-500 dark:text-zinc-300">Select a range</dd>
                            </template>
                        </dl>
                    </div>
                    <Button v-if="usage === 'unused' && items.length > 0" size="sm" class="mt-4" @click="selectAllShown"
                        >Select all shown</Button
                    >
                </div>

                <div class="mt-6 flex items-center justify-between gap-4 max-md:hidden">
                    <Button class="w-full" @click="open = false">{{
                        mediaLibrary.gallery ? 'Close' : 'Cancel'
                    }}</Button>
                    <Button
                        v-if="!mediaLibrary.gallery && selected.length > 0"
                        variant="primary"
                        class="w-full"
                        @click="insert"
                        >Insert</Button
                    >
                </div>
            </div>
        </div>

        <div
            v-if="!pexelsMode"
            class="sticky -bottom-6 z-10 -mx-6 -mb-6 grid gap-3 border-t border-zinc-200 bg-white px-6 py-3 md:hidden dark:border-zinc-700 dark:bg-zinc-800"
            data-media-bar
        >
            <div v-if="first" class="flex items-center gap-2">
                <button
                    type="button"
                    class="min-w-0 flex-1 truncate text-start text-sm font-medium text-zinc-800 dark:text-white"
                    @click="panel?.scrollIntoView({ block: 'start' })"
                >
                    {{ selected.length === 1 ? first.alt_text || first.filename : `${selected.length} items selected` }}
                </button>
                <Button
                    v-if="selected.length === 1"
                    icon="pencil-square"
                    square
                    size="sm"
                    aria-label="Edit"
                    @click="startEdit"
                />
                <Button icon="arrow-down-tray" square size="sm" aria-label="Download" @click="download" />
                <Button icon="trash" square size="sm" aria-label="Delete" @click="confirmDelete" />
                <Button icon="x-mark" square size="sm" aria-label="Clear selection" @click="selected = []" />
            </div>
            <div class="flex gap-3">
                <Button class="flex-1" @click="open = false">{{ mediaLibrary.gallery ? 'Close' : 'Cancel' }}</Button>
                <Button
                    v-if="!mediaLibrary.gallery && selected.length > 0"
                    variant="primary"
                    class="flex-1"
                    @click="insert"
                    >Insert</Button
                >
            </div>
        </div>
    </Modal>

    <Modal label="Edit file" v-model:open="editing" class="sm:min-w-88">
        <form class="space-y-6" @submit.prevent="saveEdit">
            <div>
                <Heading size="lg">Edit file</Heading>
                <Text class="mt-2">Modifying this item will update its content and details everywhere it’s used.</Text>
            </div>
            <Input
                v-model="altText"
                :label="first?.type === 'image' ? 'Description' : 'Name'"
                :description="
                    first?.type === 'image' ? 'What the image shows, for visitors who can’t see it.' : undefined
                "
                :error="editError"
                autofocus
            />
            <Switch
                v-if="first?.type === 'document'"
                v-model="makePrivate"
                label="Private"
                description="Only signed-in staff can open it. Hidden on the site."
            />
            <div class="flex gap-2">
                <Spacer />
                <Button variant="ghost" @click="editing = false">Cancel</Button>
                <Button type="submit" variant="primary" :loading="saving">Save</Button>
            </div>
        </form>
    </Modal>

    <Modal
        :label="blocked.length > 0 ? 'In use' : 'Delete'"
        v-model:open="confirmingDelete"
        class="sm:min-w-88 sm:max-w-lg"
    >
        <div v-if="checkingUsage" class="flex justify-center py-6">
            <Icon name="arrow-path" class="size-5 animate-spin text-zinc-400" />
        </div>
        <div v-else-if="blocked.length > 0" class="space-y-6">
            <div>
                <Heading size="lg">{{ blocked.length > 1 ? 'Files in use' : 'File in use' }}</Heading>
                <Text class="mt-2">{{
                    blocked.length > 1
                        ? `${blocked.length} of the selected files are in use and can’t be deleted.`
                        : 'This file is in use and can’t be deleted.'
                }}</Text>
            </div>
            <div class="max-h-64 space-y-4 overflow-y-auto">
                <div v-for="entry in blocked" :key="entry.id">
                    <Text v-if="blocked.length > 1" variant="strong" class="truncate text-sm">{{
                        entry.filename
                    }}</Text>
                    <Text variant="subtle" class="text-sm">Used in:</Text>
                    <ul class="mt-1 list-disc space-y-0.5 ps-5 text-sm text-zinc-700 dark:text-zinc-300">
                        <li v-for="label in entry.labels" :key="label">{{ label }}</li>
                    </ul>
                </div>
            </div>
            <Text variant="subtle" class="text-sm">Remove it from those places first, then you can delete it.</Text>
            <div class="flex gap-2">
                <Spacer />
                <Button variant="ghost" @click="confirmingDelete = false">Close</Button>
                <Button v-if="deletableCount > 0" variant="danger" :loading="deleting" @click="destroy"
                    >Delete the other {{ deletableCount }}</Button
                >
            </div>
        </div>
        <div v-else class="space-y-6">
            <div>
                <Heading size="lg">{{ selected.length > 1 ? 'Delete files?' : 'Delete file?' }}</Heading>
                <Text class="mt-2">
                    {{
                        selected.length > 1
                            ? `You’re about to delete ${selected.length} files.`
                            : `You’re about to delete the file ${first?.filename ?? ''}`
                    }}
                    <br />Are you sure? This action cannot be reversed.
                </Text>
            </div>
            <div class="flex gap-2">
                <Spacer />
                <Button variant="ghost" @click="confirmingDelete = false">Cancel</Button>
                <Button variant="danger" :loading="deleting" @click="destroy">Yes, delete</Button>
            </div>
        </div>
    </Modal>
</template>
