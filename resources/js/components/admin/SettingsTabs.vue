<script setup lang="ts">
import PillTabs from '@/components/admin/PillTabs.vue';
import { useAdmin } from '@/lib/admin';

const { currentSection, url } = useAdmin();
</script>

<template>
    <PillTabs v-if="currentSection && currentSection.tabs.length > 1" :tabs="currentSection.tabs" :url="url" />
</template>
