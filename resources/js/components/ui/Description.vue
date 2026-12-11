<script setup lang="ts">
import { cn } from '@/lib/cn';

const props = defineProps<{ class?: string }>();
</script>

<template>
    <div :class="cn('text-sm text-zinc-500 dark:text-white/60', props.class)">
        <slot />
    </div>
</template>
