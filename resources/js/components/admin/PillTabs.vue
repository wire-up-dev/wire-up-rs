<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { onMounted, useTemplateRef, watch } from 'vue';
import { Badge } from '@/components/ui';
import { cn } from '@/lib/cn';
import { currentPath, isCurrent, type PillTab } from '@/lib/admin';

const props = defineProps<{ tabs: PillTab[]; url: string; exact?: boolean }>();

function selected(href: string): boolean {
    return props.exact ? currentPath(props.url) === href : isCurrent(props.url, href);
}

const row = useTemplateRef<HTMLElement>('row');

function showCurrent(): void {
    const current = row.value?.querySelector('[aria-current]');

    if (current) {
        center(current);
    }
}

function center(element: Element): void {
    if (!row.value) {
        return;
    }

    const visible = row.value.getBoundingClientRect();
    const tab = element.getBoundingClientRect();

    row.value.scrollLeft += tab.left + tab.width / 2 - (visible.left + visible.width / 2);
}

function showFocused({ currentTarget }: FocusEvent): void {
    const tab = currentTarget as HTMLElement;

    if (tab.matches(':focus-visible')) {
        center(tab);
    }
}

onMounted(showCurrent);
watch(() => props.url, showCurrent, { flush: 'post' });
</script>

<template>
    <nav ref="row" aria-label="Section" class="-mx-1 -mt-1 mb-7 flex gap-1 overflow-x-auto p-1">
        <Link
            v-for="tab in tabs"
            :key="tab.href"
            :href="tab.href"
            :aria-current="selected(tab.href) ? 'page' : undefined"
            @focus="showFocused"
            :class="
                cn(
                    'inline-flex shrink-0 items-center rounded-full px-3 py-1.5 text-sm font-medium whitespace-nowrap pointer-coarse:py-2.5',
                    selected(tab.href)
                        ? 'bg-zinc-800 text-white dark:bg-white dark:text-zinc-800'
                        : 'text-zinc-500 hover:bg-zinc-800/5 hover:text-zinc-800 dark:text-zinc-400 dark:hover:bg-white/10 dark:hover:text-white',
                )
            "
        >
            {{ tab.label }}
            <Badge
                v-if="tab.badge"
                size="sm"
                :class="
                    cn('ms-1.5', selected(tab.href) && 'bg-white/20 text-white dark:bg-zinc-800/10 dark:text-zinc-800')
                "
                >{{ tab.badge }}</Badge
            >
        </Link>
    </nav>
</template>
