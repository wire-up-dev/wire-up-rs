<script setup lang="ts">
import { DropdownMenuItemIndicator, DropdownMenuRadioItem } from 'reka-ui';
import { cn } from '@/lib/cn';
import Icon from './Icon.vue';
import { menuItemClasses } from './menu';

defineProps<{ value: string; disabled?: boolean }>();
</script>

<template>
    <DropdownMenuRadioItem :value="value" :disabled="disabled" :class="cn(menuItemClasses, 'pl-8')">
        <DropdownMenuItemIndicator class="absolute left-2 inline-flex items-center">
            <Icon name="check" variant="micro" />
        </DropdownMenuItemIndicator>
        <slot />
    </DropdownMenuRadioItem>
</template>
