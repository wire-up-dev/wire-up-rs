<script setup lang="ts">
import { ListboxFilter } from 'reka-ui';
import Icon from './Icon.vue';
import ModalClose from './ModalClose.vue';

withDefaults(defineProps<{ placeholder?: string; closable?: boolean; autofocus?: boolean }>(), { autofocus: true });

const model = defineModel<string>({ default: '' });
</script>

<template>
    <div class="flex items-center gap-3 border-b border-zinc-200 px-4 dark:border-white/10">
        <Icon name="magnifying-glass" variant="mini" class="shrink-0 text-zinc-400" />
        <ListboxFilter
            v-model="model"
            :auto-focus="autofocus"
            :placeholder="placeholder"
            class="h-12 w-full bg-transparent text-base text-zinc-800 placeholder:text-zinc-500 dark:placeholder:text-white/60 focus:outline-hidden sm:text-sm dark:text-white"
        />
        <ModalClose v-if="closable">
            <button
                type="button"
                class="rounded-md p-1 text-zinc-400 hover:text-zinc-800 dark:hover:text-white"
                aria-label="Close"
            >
                <Icon name="x-mark" variant="mini" />
            </button>
        </ModalClose>
    </div>
</template>
