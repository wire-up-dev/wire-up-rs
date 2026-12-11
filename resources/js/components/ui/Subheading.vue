<script setup lang="ts">
import { cn } from '@/lib/cn';

const props = withDefaults(defineProps<{ size?: 'base' | 'sm' | 'lg' | 'xl'; class?: string }>(), { size: 'base' });

const sizes = { base: 'text-sm', sm: 'text-xs', lg: 'text-base', xl: 'text-lg' };
</script>

<template>
    <div :class="cn(sizes[size], 'text-zinc-500 dark:text-white/70', props.class)">
        <slot />
    </div>
</template>
