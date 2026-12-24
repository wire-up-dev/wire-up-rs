<script setup lang="ts">
import { cn } from '@/lib/cn';

const props = defineProps<{ tappable?: boolean; class?: string }>();

function openLink(event: MouseEvent): void {
    const touch = (event as PointerEvent).pointerType === 'touch' || matchMedia('(pointer: coarse)').matches;

    if (
        !props.tappable ||
        !touch ||
        (event.target as HTMLElement).closest('a, button, input, label, [role=menu], [role=checkbox]')
    ) {
        return;
    }

    (event.currentTarget as HTMLElement).querySelector<HTMLAnchorElement>('a[href]')?.click();
}
</script>

<template>
    <tr :class="cn(props.class)" @click="openLink">
        <slot />
    </tr>
</template>
