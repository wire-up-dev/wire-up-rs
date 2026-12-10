<script setup lang="ts">
import { cn } from '@/lib/cn';

defineProps<{ class?: string }>();
</script>

<template>
    <div :class="cn('animate-pulse rounded-md bg-zinc-100 dark:bg-white/5', $props.class)" aria-hidden="true" />
</template>
