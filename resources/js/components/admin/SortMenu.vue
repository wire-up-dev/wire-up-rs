<script setup lang="ts">
import { Button, Dropdown, Menu, MenuRadio, MenuRadioGroup, MenuSeparator } from '@/components/ui';

defineProps<{ options: { value: string; label: string }[]; sort: string; direction: 'asc' | 'desc' }>();
defineEmits<{ sort: [column: string, direction: 'asc' | 'desc'] }>();
</script>

<template>
    <Dropdown>
        <template #trigger>
            <Button size="sm" icon="arrows-up-down" icon-variant="outline" class="shrink-0 md:hidden">Sort</Button>
        </template>
        <Menu>
            <MenuRadioGroup
                :model-value="sort"
                heading="Sort by"
                @update:model-value="$emit('sort', String($event), $event === 'updated_at' ? 'desc' : 'asc')"
            >
                <MenuRadio v-for="option in options" :key="option.value" :value="option.value">{{
                    option.label
                }}</MenuRadio>
            </MenuRadioGroup>
            <MenuSeparator />
            <MenuRadioGroup
                :model-value="direction"
                heading="Order"
                @update:model-value="$emit('sort', sort, $event === 'desc' ? 'desc' : 'asc')"
            >
                <MenuRadio value="asc">Ascending</MenuRadio>
                <MenuRadio value="desc">Descending</MenuRadio>
            </MenuRadioGroup>
        </Menu>
    </Dropdown>
</template>
