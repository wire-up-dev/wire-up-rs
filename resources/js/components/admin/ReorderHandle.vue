<script setup lang="ts" generic="T">
import { nextTick, useTemplateRef } from 'vue';
import { Icon } from '@/components/ui';
import { announce } from '@/lib/announce';

const props = defineProps<{ index: number; name: string }>();

const items = defineModel<T[]>({ required: true });

const handle = useTemplateRef<HTMLElement>('handle');

function move(by: -1 | 1): void {
    const target = props.index + by;
    const next = [...items.value];

    if (target < 0 || target >= next.length) {
        return;
    }

    const list = handle.value?.closest('[data-reorder-list]');
    next.splice(target, 0, ...next.splice(props.index, 1));
    items.value = next;
    announce(`${props.name} moved to ${target + 1} of ${next.length}.`);
    void nextTick(() => list?.children[target]?.querySelector<HTMLElement>('[data-reorder-handle]')?.focus());
}
</script>

<template>
    <button
        ref="handle"
        type="button"
        data-reorder-handle
        :aria-label="`Reorder ${name}`"
        title="Drag, or use the up and down arrow keys"
        class="relative shrink-0 touch-target cursor-grab rounded-md text-zinc-400 hover:text-zinc-600 dark:hover:text-zinc-200"
        @keydown.up.prevent="move(-1)"
        @keydown.down.prevent="move(1)"
    >
        <slot><Icon name="bars-3" class="size-5" /></slot>
    </button>
</template>
