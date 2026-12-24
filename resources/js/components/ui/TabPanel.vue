<script setup lang="ts">
import { TabsContent } from 'reka-ui';
import { cn } from '@/lib/cn';

const props = defineProps<{ name: string; class?: string }>();
</script>

<template>
    <TabsContent :value="name" :tabindex="-1" :class="cn('outline-hidden', props.class)">
        <slot />
    </TabsContent>
</template>
