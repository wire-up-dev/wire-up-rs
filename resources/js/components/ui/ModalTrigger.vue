<script setup lang="ts">
import { onBeforeUnmount, onMounted } from 'vue';
import { modal } from '@/lib/modals';

const props = defineProps<{ name: string; shortcut?: string }>();

function matches(event: KeyboardEvent): boolean {
    if (!props.shortcut) {
        return false;
    }

    const parts = props.shortcut.toLowerCase().split('.');
    const key = parts.pop();
    const meta = parts.includes('cmd') || parts.includes('meta');
    const ctrl = parts.includes('ctrl');
    const shift = parts.includes('shift');

    return (
        event.key.toLowerCase() === key &&
        (meta ? event.metaKey || event.ctrlKey : !event.metaKey) &&
        (ctrl ? event.ctrlKey : true) &&
        (shift ? event.shiftKey : !event.shiftKey)
    );
}

function onKeydown(event: KeyboardEvent) {
    if (matches(event)) {
        event.preventDefault();
        modal(props.name).show();
    }
}

onMounted(() => window.addEventListener('keydown', onKeydown));
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown));
</script>

<template>
    <div class="contents" :data-modal-trigger="name" @click="modal(name).show()">
        <slot />
    </div>
</template>
