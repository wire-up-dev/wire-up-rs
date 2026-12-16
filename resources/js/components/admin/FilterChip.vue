<script setup lang="ts">
import { Badge } from '@/components/ui';
</script>

<template>
    <Badge as="button" size="sm" icon="x-mark" class="shrink-0">
        <span class="sr-only">Remove filter:</span>
        <slot />
    </Badge>
</template>
