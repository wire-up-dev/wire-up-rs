<script setup lang="ts">
import { openSidebar, sidebar } from '@/lib/sidebar';
import Button from './Button.vue';
</script>

<template>
    <Button
        variant="subtle"
        icon="bars-2"
        square
        class="shrink-0 lg:hidden"
        aria-label="Open navigation"
        aria-controls="admin-navigation"
        :aria-expanded="sidebar.mobileOpen"
        @click="openSidebar"
    />
</template>
