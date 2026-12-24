<script setup lang="ts">
import { DropdownMenuLabel, DropdownMenuRadioGroup } from 'reka-ui';

defineProps<{ heading?: string }>();

const model = defineModel<string>();
</script>

<template>
    <DropdownMenuLabel v-if="heading" class="px-2 py-1.5 text-xs font-medium text-zinc-500 dark:text-zinc-300">{{
        heading
    }}</DropdownMenuLabel>
    <DropdownMenuRadioGroup v-model="model">
        <slot />
    </DropdownMenuRadioGroup>
</template>
