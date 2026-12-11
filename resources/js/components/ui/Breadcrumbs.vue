<script setup lang="ts">
import { cn } from '@/lib/cn';

const props = defineProps<{ class?: string }>();
</script>

<template>
    <nav aria-label="Breadcrumb" :class="cn('min-w-0', props.class)">
        <ol class="flex min-w-0 items-center">
            <slot />
        </ol>
    </nav>
</template>
