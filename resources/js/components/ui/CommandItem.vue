<script setup lang="ts">
import { ListboxItem } from 'reka-ui';
import Icon from './Icon.vue';
import type { IconName } from './icons';

defineProps<{ value: string; icon?: IconName; description?: string; disabled?: boolean }>();
</script>

<template>
    <ListboxItem
        :value="value"
        :disabled="disabled"
        class="flex cursor-default items-center gap-3 rounded-lg px-2 py-2 text-sm pointer-coarse:py-2.5 text-zinc-800 outline-hidden select-none data-[highlighted]:bg-zinc-800/5 data-[disabled]:opacity-50 dark:text-white dark:data-[highlighted]:bg-white/10"
    >
        <Icon v-if="icon" :name="icon" variant="mini" class="shrink-0 text-zinc-400" />
        <span class="truncate"><slot /></span>
        <span
            v-if="description"
            class="min-w-20 flex-1 truncate pl-2 text-right text-xs text-zinc-600 dark:text-zinc-300"
            >{{ description }}</span
        >
    </ListboxItem>
</template>
