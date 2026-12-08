<script setup lang="ts">
import { ListboxContent } from 'reka-ui';
import { cn } from '@/lib/cn';

const props = defineProps<{ class?: string }>();
</script>

<template>
    <ListboxContent :class="cn('max-h-96 overflow-y-auto p-2', props.class)">
        <slot />
    </ListboxContent>
</template>
