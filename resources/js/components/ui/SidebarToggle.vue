<script setup lang="ts">
import { openSidebar } from '@/lib/sidebar';
import Button from './Button.vue';
</script>

<template>
    <Button variant="subtle" icon="bars-2" square class="lg:hidden" aria-label="Open navigation" @click="openSidebar" />
</template>
