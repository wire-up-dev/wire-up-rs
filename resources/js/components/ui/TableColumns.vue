<script setup lang="ts">
import { cn } from '@/lib/cn';

const props = defineProps<{ sticky?: boolean; class?: string }>();
</script>

<template>
    <thead :class="cn('border-b border-zinc-800/10 dark:border-white/20', sticky && 'sticky top-0 z-10', props.class)">
        <tr>
            <slot />
        </tr>
    </thead>
</template>
