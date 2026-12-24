<script setup lang="ts">
import type { ClassValue } from 'clsx';
import { cn } from '@/lib/cn';

const props = withDefaults(
    defineProps<{
        size?: 'base' | 'sm';
        class?: ClassValue;
    }>(),
    { size: 'base' },
);
</script>

<template>
    <div
        :class="
            cn(
                'rounded-xl border border-zinc-200 bg-white shadow-xs dark:border-white/10 dark:bg-white/10',
                size === 'sm' ? 'p-4' : 'p-6',
                props.class,
            )
        "
    >
        <slot />
    </div>
</template>
