<script setup lang="ts">
import { cn } from '@/lib/cn';

const props = defineProps<{ class?: string }>();
</script>

<template>
    <nav aria-label="Breadcrumb" :class="cn('min-w-0', props.class)">
        <ol class="flex min-w-0 items-center gap-1.5 text-sm">
            <slot />
        </ol>
    </nav>
</template>
