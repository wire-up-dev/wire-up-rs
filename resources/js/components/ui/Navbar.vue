<script setup lang="ts">
import { cn } from '@/lib/cn';

const props = defineProps<{ scrollable?: boolean; class?: string }>();
</script>

<template>
    <nav :class="cn('flex min-w-0 items-center gap-1', scrollable && 'overflow-x-auto', props.class)">
        <slot />
    </nav>
</template>
