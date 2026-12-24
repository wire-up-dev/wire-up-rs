<script setup lang="ts" generic="T extends BlockItem">
import { VueDraggable } from 'vue-draggable-plus';
import { Button, Card, Heading, Icon, Label } from '@/components/ui';
import type { BlockTypeOption } from '@/lib/blocks';
import { newItem, openItems as open, type BlockItem } from './fields';

const props = withDefaults(
    defineProps<{
        label: string;
        noun: string;
        blockType: BlockTypeOption;
        title: (item: T) => string;
        bodyClass?: string;
    }>(),
    { bodyClass: 'flex flex-col gap-4' },
);

const items = defineModel<T[]>({ required: true });

function key(item: T, index: number): string {
    return item.id ?? String(index);
}

function toggle(item: T, index: number): void {
    const id = key(item, index);

    if (open.has(id)) {
        open.delete(id);
    } else {
        open.add(id);
    }
}

function add(): void {
    if (props.blockType.max_items !== null && items.value.length >= props.blockType.max_items) {
        return;
    }

    const item = newItem(props.blockType) as T;
    items.value = [...items.value, item];
    open.add(key(item, items.value.length - 1));
}

function remove(index: number): void {
    items.value = items.value.filter((_, position) => position !== index);
}
</script>

<template>
    <div class="flex flex-col gap-2">
        <Label>{{ label }}</Label>

        <VueDraggable v-model="items" handle="[data-item-handle]" :animation="150" class="flex flex-col gap-3">
            <Card v-for="(item, index) in items" :key="key(item, index)" size="sm" class="overflow-hidden p-0!">
                <div class="flex items-center justify-between gap-3 bg-zinc-100 px-3 py-2 dark:bg-white/10">
                    <div
                        data-item-handle
                        class="relative touch-target cursor-grab text-zinc-400"
                        title="Drag to reorder"
                    >
                        <Icon name="bars-3" variant="mini" />
                    </div>

                    <button
                        type="button"
                        class="flex min-w-0 grow items-center gap-2 rounded-md text-left"
                        :aria-expanded="open.has(key(item, index))"
                        @click="toggle(item, index)"
                    >
                        <Heading class="truncate">{{ title(item) || `${noun} ${index + 1}` }}</Heading>
                    </button>

                    <div class="flex shrink-0 items-center gap-1">
                        <Button
                            type="button"
                            size="sm"
                            variant="subtle"
                            :icon="open.has(key(item, index)) ? 'chevron-up' : 'chevron-down'"
                            aria-label="Toggle"
                            :aria-expanded="open.has(key(item, index))"
                            @click="toggle(item, index)"
                        />
                        <Button
                            type="button"
                            size="sm"
                            variant="subtle"
                            icon="trash"
                            :aria-label="`Remove ${noun.toLowerCase()}`"
                            @click="remove(index)"
                        />
                    </div>
                </div>

                <div v-if="open.has(key(item, index))" :class="['p-4', bodyClass]">
                    <slot :item="item" :index="index" />
                </div>
            </Card>
        </VueDraggable>

        <div v-if="blockType.max_items === null || items.length < blockType.max_items">
            <Button type="button" size="sm" icon="plus" @click="add">Add {{ noun.toLowerCase() }}</Button>
        </div>
    </div>
</template>
