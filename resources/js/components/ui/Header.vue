<script setup lang="ts">
import { cn } from '@/lib/cn';

const props = withDefaults(defineProps<{ sticky?: boolean; class?: string }>(), { sticky: true });
</script>

<template>
    <header :class="cn('flex min-h-14 items-center gap-2 px-4 lg:px-6', sticky && 'sticky top-0 z-30', props.class)">
        <slot />
    </header>
</template>
