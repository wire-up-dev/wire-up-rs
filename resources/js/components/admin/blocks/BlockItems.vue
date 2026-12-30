<script setup lang="ts" generic="T extends BlockItem">
import { VueDraggable } from 'vue-draggable-plus';
import { Button, Card, Heading, Icon, Label } from '@/components/ui';
import ReorderHandle from '@/components/admin/ReorderHandle.vue';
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

        <VueDraggable
            v-model="items"
            handle="[data-item-handle]"
            data-reorder-list
            :animation="150"
            class="flex flex-col gap-3"
        >
            <Card v-for="(item, index) in items" :key="key(item, index)" size="sm" class="overflow-hidden p-0!">
                <div class="flex items-center justify-between gap-3 bg-zinc-100 px-3 py-2 dark:bg-white/10">
                    <ReorderHandle
                        data-item-handle
                        v-model="items"
                        :index="index"
                        :name="title(item) || `${noun.toLowerCase()} ${index + 1}`"
                        ><Icon name="bars-3" variant="mini"
                    /></ReorderHandle>

                    <button
                        type="button"
                        class="group relative flex min-w-0 grow touch-target-y items-center gap-2 rounded-md text-left"
                        :aria-expanded="open.has(key(item, index))"
                        :data-item-toggle="key(item, index)"
                        @click="toggle(item, index)"
                    >
                        <Heading class="truncate">{{ title(item) || `${noun} ${index + 1}` }}</Heading>
                        <Icon
                            :name="open.has(key(item, index)) ? 'chevron-up' : 'chevron-down'"
                            variant="mini"
                            class="ml-auto shrink-0 text-zinc-400 group-hover:text-zinc-800 dark:group-hover:text-white"
                        />
                    </button>

                    <div class="flex shrink-0 items-center gap-1">
                        <Button
                            type="button"
                            size="sm"
                            variant="subtle"
                            icon="trash"
                            :aria-label="`Remove ${title(item) || `${noun.toLowerCase()} ${index + 1}`}`"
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
