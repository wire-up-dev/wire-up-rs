<script setup lang="ts">
import { cn } from '@/lib/cn';

const props = defineProps<{ class?: string }>();
</script>

<template>
    <div :class="cn('grid gap-2', props.class)" data-field>
        <slot />
    </div>
</template>
