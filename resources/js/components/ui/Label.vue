<script setup lang="ts">
import { cn } from '@/lib/cn';
import Badge from './Badge.vue';

const props = defineProps<{ for?: string; badge?: string; class?: string }>();
</script>

<template>
    <label
        :for="props.for"
        :class="
            cn(
                'inline-flex items-center gap-2 text-sm leading-tight font-medium text-zinc-800 select-none dark:text-white',
                props.class,
            )
        "
    >
        <slot />
        <Badge v-if="badge" size="sm" color="zinc">{{ badge }}</Badge>
    </label>
</template>
