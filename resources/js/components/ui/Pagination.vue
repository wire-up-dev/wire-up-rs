<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { computed } from 'vue';
import { cn } from '@/lib/cn';
import Icon from './Icon.vue';
import type { Paginator, PaginatorLink } from './pagination';

const props = defineProps<{ paginator: Paginator; class?: string }>();

const pages = computed<PaginatorLink[]>(() => (props.paginator.links ?? []).slice(1, -1));

const hasPages = computed(() => Boolean(props.paginator.prev_page_url || props.paginator.next_page_url));

const button =
    'relative inline-flex h-8 min-w-8 touch-target items-center justify-center rounded-md px-2 text-sm text-zinc-600 hover:bg-zinc-800/5 dark:text-zinc-300 dark:hover:bg-white/10';
</script>

<template>
    <nav v-if="hasPages" :class="cn('flex items-center justify-between gap-4', props.class)" aria-label="Pagination">
        <div class="text-sm text-zinc-500 dark:text-zinc-300">
            <template v-if="paginator.total !== undefined">
                Showing {{ paginator.from ?? 0 }} to {{ paginator.to ?? 0 }} of {{ paginator.total }}
            </template>
        </div>
        <div class="flex items-center gap-1">
            <component
                :is="paginator.prev_page_url ? Link : 'span'"
                :href="paginator.prev_page_url ?? undefined"
                preserve-scroll
                :class="cn(button, !paginator.prev_page_url && 'pointer-events-none opacity-40')"
                aria-label="Previous"
            >
                <Icon name="chevron-left" variant="micro" />
            </component>
            <template v-for="(link, index) in pages" :key="index">
                <span v-if="!link.url" class="px-1 text-sm text-zinc-400">…</span>
                <Link
                    v-else
                    :href="link.url"
                    preserve-scroll
                    :class="
                        cn(
                            button,
                            link.active && 'bg-zinc-800/5 font-medium text-zinc-800 dark:bg-white/10 dark:text-white',
                        )
                    "
                    :aria-current="link.active ? 'page' : undefined"
                >
                    {{ link.label }}
                </Link>
            </template>
            <component
                :is="paginator.next_page_url ? Link : 'span'"
                :href="paginator.next_page_url ?? undefined"
                preserve-scroll
                :class="cn(button, !paginator.next_page_url && 'pointer-events-none opacity-40')"
                aria-label="Next"
            >
                <Icon name="chevron-right" variant="micro" />
            </component>
        </div>
    </nav>
</template>
