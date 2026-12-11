<script setup lang="ts">
import { cn } from '@/lib/cn';

const props = withDefaults(defineProps<{ sticky?: boolean; class?: string }>(), { sticky: true });
</script>

<template>
    <header
        :class="cn('flex min-h-14 items-center gap-2 px-6 py-3 lg:px-8', sticky && 'sticky top-0 z-30', props.class)"
    >
        <slot />
    </header>
</template>
