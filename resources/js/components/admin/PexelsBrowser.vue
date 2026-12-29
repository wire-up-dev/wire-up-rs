<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { Button, Heading, Icon, Input, Select, Text } from '@/components/ui';
import { getJson, postJson, ValidationFailed } from '@/lib/http';
import { readableDuration, type MediaItem } from '@/lib/media';
import { clearFailures, toast } from '@/lib/toast';

type PexelsKind = 'image' | 'video';

interface PexelsResult {
    id: number;
    type: PexelsKind;
    thumb: string;
    preview: string;
    width: number;
    height: number;
    duration: number | null;
    photographer: string;
    photographer_url: string;
    pexels_url: string;
    alt: string;
    avg_color: string;
    download_url: string;
}

interface PexelsPage {
    results: PexelsResult[];
    has_more: boolean;
    error?: string;
}

const props = defineProps<{ kinds: PexelsKind[] }>();
const emit = defineEmits<{ close: []; imported: [media: MediaItem] }>();

const kind = ref<PexelsKind>(props.kinds[0] ?? 'image');
const query = ref('');
const page = ref(1);
const results = ref<PexelsResult[]>([]);
const hasMore = ref(false);
const loaded = ref(false);
const loading = ref(false);
const importing = ref(false);
const preview = ref<PexelsResult | null>(null);
const sentinel = ref<HTMLElement | null>(null);

const previewTitle = computed(() =>
    preview.value ? preview.value.alt || `Photo by ${preview.value.photographer}` : '',
);

function credit(item: PexelsResult): string {
    return `${item.type === 'video' ? 'Video' : 'Photo'} by ${item.photographer} on Pexels`;
}

let requestId = 0;

async function search(more = false) {
    const id = ++requestId;
    loading.value = true;
    clearFailures('pexels');
    if (!more) {
        preview.value = null;
    }

    const next = more ? page.value + 1 : 1;
    const parameters = new URLSearchParams({ kind: kind.value, page: String(next) });
    if (query.value.trim() !== '') {
        parameters.set('query', query.value.trim());
    }

    try {
        const response = await getJson<PexelsPage>(`/admin/media/pexels?${parameters.toString()}`);
        if (id !== requestId) {
            return;
        }

        if (response.error) {
            toast({ variant: 'danger', text: response.error, about: 'pexels' });
        }
        page.value = next;
        results.value = more ? [...results.value, ...response.results] : response.results;
        hasMore.value = response.has_more;
        loaded.value = true;
    } catch {
        if (id === requestId) {
            toast({ variant: 'danger', text: 'Pexels couldn’t be reached. Try again in a moment.', about: 'pexels' });
        }
    } finally {
        if (id === requestId) {
            loading.value = false;
        }
    }
}

async function importPreview() {
    if (!preview.value || importing.value) {
        return;
    }
    importing.value = true;
    clearFailures('pexels');

    try {
        const response = await postJson<{ media: MediaItem }>('/admin/media/pexels', {
            kind: preview.value.type,
            id: preview.value.id,
        });
        emit('imported', response.media);
    } catch (error) {
        toast({
            variant: 'danger',
            about: 'pexels',
            heading: 'Import failed',
            text:
                error instanceof ValidationFailed
                    ? error.message
                    : 'We couldn’t import that file from Pexels. Please try again.',
        });
    } finally {
        importing.value = false;
    }
}

let searchTimer: ReturnType<typeof setTimeout> | undefined;

watch(query, () => {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => void search(), 500);
});
watch(kind, () => {
    results.value = [];
    loaded.value = false;
    void search();
});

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
    observer = new IntersectionObserver(
        (entries) => {
            if (entries.some((entry) => entry.isIntersecting) && hasMore.value && !loading.value) {
                void search(true);
            }
        },
        { rootMargin: '100px' },
    );
    void nextTick(() => {
        if (sentinel.value) {
            observer?.observe(sentinel.value);
        }
    });
    void search();
});

onBeforeUnmount(() => {
    observer?.disconnect();
    clearTimeout(searchTimer);
});
</script>

<template>
    <div class="grid gap-6 md:grid-cols-7">
        <div class="md:col-span-5">
            <div class="mb-6 flex flex-col justify-between gap-4 md:flex-row md:items-center md:gap-6">
                <Heading class="me-1 text-lg">Search Pexels</Heading>
                <div class="flex items-center gap-3">
                    <Select v-if="kinds.length > 1" v-model="kind" aria-label="Type" class="w-full sm:shrink-0 md:w-40">
                        <option value="image">Photos</option>
                        <option value="video">Videos</option>
                    </Select>
                    <Input
                        v-model="query"
                        aria-label="Search Pexels"
                        icon="magnifying-glass"
                        placeholder="Search Pexels..."
                        clearable
                        class="w-full sm:shrink-0 md:w-52"
                    />
                    <Button
                        square
                        variant="filled"
                        icon="x-mark"
                        tooltip="Back to library"
                        aria-label="Back to library"
                        @click="emit('close')"
                    />
                </div>
            </div>

            <div class="flex flex-col md:h-[calc(100vh-16rem)]">
                <div
                    :class="[
                        'grid min-h-100 grow grid-cols-2 content-start gap-4 overflow-y-auto overscroll-contain p-2 md:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5',
                        loading && loaded && 'opacity-60',
                    ]"
                >
                    <template v-if="!loaded">
                        <div
                            v-for="index in 10"
                            :key="`skeleton-${index}`"
                            class="aspect-square animate-pulse rounded-sm bg-zinc-100 dark:bg-white/5"
                        />
                    </template>

                    <button
                        v-for="item in results"
                        :key="`${item.type}-${item.id}`"
                        type="button"
                        class="group relative cursor-pointer rounded-lg text-left"
                        :aria-pressed="preview?.id === item.id"
                        @click="preview = item"
                    >
                        <img
                            :src="item.thumb"
                            :alt="item.alt"
                            loading="lazy"
                            :class="[
                                'aspect-square w-full rounded-sm border border-zinc-200 object-contain dark:border-white/20',
                                preview?.id === item.id &&
                                    'outline-3 outline-offset-3 outline-sky-500 dark:outline-sky-600',
                            ]"
                            :style="{ backgroundColor: item.avg_color || 'transparent' }"
                        />
                        <span
                            v-if="item.type === 'video'"
                            class="absolute top-2 right-2 flex items-center gap-1 rounded-full bg-black/60 px-2 py-1"
                        >
                            <Icon name="video-camera" class="size-3.5 text-white" />
                            <span v-if="item.duration" class="text-[11px] leading-none text-white">{{
                                readableDuration(item.duration).slice(3)
                            }}</span>
                        </span>
                        <span
                            class="absolute inset-x-0 bottom-0 flex items-end rounded-b-sm bg-linear-to-t from-black/75 to-transparent p-2 pt-6 opacity-0 transition group-hover:opacity-100"
                        >
                            <a
                                :href="item.photographer_url"
                                target="_blank"
                                rel="noopener noreferrer"
                                class="truncate text-xs text-white/90 hover:text-white"
                                @click.stop
                                >{{ credit(item) }}</a
                            >
                        </span>
                    </button>

                    <div v-if="loaded && results.length === 0" class="col-span-full py-10 text-center">
                        <Text variant="subtle">No results found on Pexels.</Text>
                    </div>

                    <div v-if="hasMore" ref="sentinel" class="col-span-full h-px" />
                </div>

                <a
                    href="https://www.pexels.com"
                    target="_blank"
                    rel="noopener noreferrer"
                    class="mt-3 inline-flex items-center gap-1.5 self-start text-xs text-zinc-500 hover:text-zinc-700 dark:text-zinc-300 dark:hover:text-zinc-200"
                >
                    Photos provided by <span class="font-semibold text-[#05A081]">Pexels</span>
                </a>
            </div>
        </div>

        <div
            class="relative flex h-full flex-col gap-4 md:col-span-2 md:border-l md:border-zinc-200 md:pl-6 md:dark:border-zinc-700"
        >
            <template v-if="preview">
                <div
                    class="overflow-hidden rounded-sm border border-zinc-300 bg-zinc-100 dark:border-zinc-800 dark:bg-zinc-700"
                >
                    <video
                        v-if="preview.type === 'video'"
                        :key="`video-${preview.id}`"
                        :src="preview.download_url"
                        :poster="preview.preview"
                        class="aspect-video w-full bg-black object-contain"
                        controls
                        preload="none"
                        playsinline
                    />
                    <img
                        v-else
                        :src="preview.preview"
                        :alt="preview.alt"
                        class="aspect-video w-full object-contain"
                        :style="{ backgroundColor: preview.avg_color || 'transparent' }"
                    />
                </div>

                <div class="mt-4 grow space-y-6">
                    <div>
                        <Heading size="lg" class="truncate">{{ previewTitle }}</Heading>
                        <Text>{{ preview.type === 'video' ? 'Video' : 'Photo' }}</Text>
                    </div>

                    <div>
                        <Heading>Information</Heading>
                        <dl class="mt-2 divide-y divide-zinc-200 text-xs dark:divide-zinc-700">
                            <div v-if="preview.width && preview.height" class="flex items-center justify-between py-2">
                                <dt class="text-zinc-500 dark:text-zinc-300">Dimensions</dt>
                                <dd class="text-zinc-700 dark:text-zinc-300">
                                    {{ preview.width }} x {{ preview.height }}
                                </dd>
                            </div>
                            <div v-if="preview.duration" class="flex items-center justify-between py-2">
                                <dt class="text-zinc-500 dark:text-zinc-300">Duration</dt>
                                <dd class="text-zinc-700 dark:text-zinc-300">
                                    {{ readableDuration(preview.duration) }}
                                </dd>
                            </div>
                            <div class="flex items-center justify-between gap-2 py-2">
                                <dt class="shrink-0 text-zinc-500 dark:text-zinc-300">Credit</dt>
                                <dd class="truncate">
                                    <a
                                        :href="preview.photographer_url"
                                        target="_blank"
                                        rel="noopener noreferrer"
                                        class="text-zinc-500 underline hover:no-underline dark:text-zinc-300"
                                        >{{ credit(preview) }}</a
                                    >
                                </dd>
                            </div>
                            <div class="flex items-center justify-between gap-2 py-2">
                                <dt class="shrink-0 text-zinc-500 dark:text-zinc-300">Source</dt>
                                <dd class="truncate">
                                    <a
                                        :href="preview.pexels_url"
                                        target="_blank"
                                        rel="noopener noreferrer"
                                        class="text-zinc-500 underline hover:no-underline dark:text-zinc-300"
                                        >View on Pexels</a
                                    >
                                </dd>
                            </div>
                        </dl>
                    </div>
                </div>
            </template>

            <div v-else class="flex grow items-center justify-center text-center">
                <Text size="sm" variant="subtle">Select a Pexels result to preview it.</Text>
            </div>

            <div class="mt-6 flex items-center justify-between gap-4">
                <Button class="w-full" @click="emit('close')">Back</Button>
                <Button v-if="preview" variant="primary" class="w-full" :loading="importing" @click="importPreview"
                    >Import</Button
                >
            </div>
        </div>
    </div>
</template>
