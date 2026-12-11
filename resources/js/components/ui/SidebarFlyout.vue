<script setup lang="ts">
import { provide } from 'vue';
import { sidebarFlyoutKey } from './sidebar';

provide(sidebarFlyoutKey, true);
</script>

<template>
    <div class="flex flex-col">
        <slot />
    </div>
</template>
