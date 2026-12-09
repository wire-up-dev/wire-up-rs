<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { Badge } from '@/components/ui';
import { cn } from '@/lib/cn';
import { isCurrent, useAdmin } from '@/lib/admin';

const { currentSection, url } = useAdmin();
</script>

<template>
    <nav v-if="currentSection && currentSection.tabs.length > 1" class="mb-8 flex gap-1 overflow-x-auto">
        <Link
            v-for="tab in currentSection.tabs"
            :key="tab.href"
            :href="tab.href"
            :aria-current="isCurrent(url, tab.href) ? 'page' : undefined"
            :class="
                cn(
                    'inline-flex shrink-0 items-center rounded-full px-3 py-1.5 text-sm font-medium whitespace-nowrap',
                    isCurrent(url, tab.href)
                        ? 'bg-zinc-800 text-white dark:bg-white dark:text-zinc-800'
                        : 'text-zinc-500 hover:bg-zinc-800/5 hover:text-zinc-800 dark:text-zinc-400 dark:hover:bg-white/10 dark:hover:text-white',
                )
            "
        >
            {{ tab.label }}
            <Badge v-if="tab.badge !== null" size="sm" class="ms-1.5">{{ tab.badge }}</Badge>
        </Link>
    </nav>
</template>
