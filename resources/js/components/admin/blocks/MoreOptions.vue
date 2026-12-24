<script setup lang="ts">
import { ref, useId } from 'vue';
import { Icon } from '@/components/ui';

const props = defineProps<{ used: boolean }>();

const id = useId();
const open = ref(props.used);
</script>

<template>
    <div>
        <button
            type="button"
            class="group relative flex w-full touch-target-y items-center justify-between gap-3 rounded-md text-left text-sm font-medium text-zinc-800 dark:text-white"
            :aria-expanded="open"
            :aria-controls="id"
            @click="open = !open"
        >
            More options
            <Icon
                :name="open ? 'chevron-up' : 'chevron-down'"
                variant="mini"
                class="shrink-0 text-zinc-400 group-hover:text-zinc-800 dark:group-hover:text-white"
            />
        </button>

        <div v-show="open" :id="id" class="mt-4 flex flex-col gap-6">
            <slot />
        </div>
    </div>
</template>
