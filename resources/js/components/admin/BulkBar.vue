<script setup lang="ts">
import { Button, Dropdown, Menu } from '@/components/ui';

defineProps<{ count: number }>();
defineEmits<{ clear: [] }>();
</script>

<template>
    <div class="flex flex-wrap items-center gap-2">
        <Dropdown>
            <template #trigger>
                <Button size="sm" icon-trailing="chevron-down" class="tabular-nums">{{ count }} selected</Button>
            </template>
            <Menu>
                <slot />
            </Menu>
        </Dropdown>
        <Button size="sm" variant="ghost" @click="$emit('clear')">Clear</Button>
    </div>
</template>
