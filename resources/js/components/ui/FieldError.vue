<script setup lang="ts">
import { cn } from '@/lib/cn';

const props = defineProps<{ message?: string; class?: string }>();
</script>

<template>
    <div
        v-if="message || $slots.default"
        data-field-error
        :class="cn('text-sm font-medium text-red-500 dark:text-red-400', props.class)"
    >
        <slot>{{ message }}</slot>
    </div>
</template>
