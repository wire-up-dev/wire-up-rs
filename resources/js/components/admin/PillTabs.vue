<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { Badge } from '@/components/ui';
import { cn } from '@/lib/cn';
import { currentPath, isCurrent, type PillTab } from '@/lib/admin';

const props = defineProps<{ tabs: PillTab[]; url: string; exact?: boolean }>();

function selected(href: string): boolean {
    return props.exact ? currentPath(props.url) === href : isCurrent(props.url, href);
}
</script>

<template>
    <nav aria-label="Section" class="mb-8 flex gap-1 overflow-x-auto">
        <Link
            v-for="tab in tabs"
            :key="tab.href"
            :href="tab.href"
            :aria-current="selected(tab.href) ? 'page' : undefined"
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
