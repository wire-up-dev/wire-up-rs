<script setup lang="ts">
import { sidebar, toggleSidebarCollapsed } from '@/lib/sidebar';
import Button from './Button.vue';
</script>

<template>
    <Button
        variant="subtle"
        size="sm"
        :icon="sidebar.collapsed ? 'chevron-double-right' : 'chevron-double-left'"
        square
        class="hidden lg:inline-flex"
        :aria-label="sidebar.collapsed ? 'Expand sidebar' : 'Collapse sidebar'"
        @click="toggleSidebarCollapsed"
    />
</template>
