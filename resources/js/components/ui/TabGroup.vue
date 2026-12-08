<script setup lang="ts">
import { TabsRoot } from 'reka-ui';
import { provide } from 'vue';
import { cn } from '@/lib/cn';
import { tabsRegisterKey } from './tabs';

const props = defineProps<{ class?: string }>();

const model = defineModel<string>();

provide(tabsRegisterKey, (name) => {
    if (model.value === undefined) {
        model.value = name;
    }
});
</script>

<template>
    <TabsRoot v-model="model" :class="cn('grid gap-4', props.class)">
        <slot />
    </TabsRoot>
</template>
