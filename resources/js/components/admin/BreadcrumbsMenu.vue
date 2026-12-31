<script setup lang="ts">
import { Button } from '@/components/ui';
import { listUrl } from '@/lib/lists';

defineProps<{ title: string; parent: { label: string; href: string } }>();
</script>

<template>
    <div class="flex min-w-0 items-center gap-1 md:hidden" data-breadcrumbs-menu>
        <Button
            :href="listUrl(parent.href)"
            variant="ghost"
            size="sm"
            icon="arrow-left"
            square
            class="shrink-0"
            :aria-label="`Back to ${parent.label}`"
        />
        <h1 class="truncate text-sm font-medium text-zinc-500 dark:text-white/80">{{ title }}</h1>
    </div>
</template>
