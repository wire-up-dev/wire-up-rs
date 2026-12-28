<script setup lang="ts">
import { cn } from '@/lib/cn';

defineProps<{ class?: string }>();
</script>

<template>
    <div
        :class="
            cn(
                'relative overflow-hidden rounded-md bg-zinc-100 dark:bg-white/5',
                'before:absolute before:inset-0 before:-translate-x-full before:animate-shimmer before:bg-linear-to-r before:from-transparent before:via-white/70 before:to-transparent dark:before:via-white/[6%] motion-reduce:before:hidden',
                $props.class,
            )
        "
        aria-hidden="true"
    >
        <slot />
    </div>
</template>
