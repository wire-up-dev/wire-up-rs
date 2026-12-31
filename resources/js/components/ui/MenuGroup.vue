<script setup lang="ts">
import { DropdownMenuGroup, DropdownMenuLabel } from 'reka-ui';

defineProps<{ heading: string }>();
</script>

<template>
    <DropdownMenuGroup>
        <DropdownMenuLabel class="px-2 py-1.5 text-xs font-medium text-zinc-500 dark:text-zinc-300">{{
            heading
        }}</DropdownMenuLabel>
        <slot />
    </DropdownMenuGroup>
</template>
