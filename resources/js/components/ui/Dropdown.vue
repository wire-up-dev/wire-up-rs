<script setup lang="ts">
import { DropdownMenuRoot, DropdownMenuTrigger } from 'reka-ui';
import { provide } from 'vue';
import { dropdownPlacementKey } from './menu';

const props = withDefaults(
    defineProps<{
        position?: 'top' | 'bottom' | 'left' | 'right';
        align?: 'start' | 'center' | 'end';
    }>(),
    { position: 'bottom', align: 'start' },
);

provide(dropdownPlacementKey, { position: props.position, align: props.align });

const open = defineModel<boolean>('open', { default: false });
</script>

<template>
    <DropdownMenuRoot v-model:open="open">
        <DropdownMenuTrigger as-child>
            <slot name="trigger" />
        </DropdownMenuTrigger>
        <slot />
    </DropdownMenuRoot>
</template>
