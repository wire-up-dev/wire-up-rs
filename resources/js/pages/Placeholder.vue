<script setup lang="ts">
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { Breadcrumbs, BreadcrumbsItem, Text } from '@/components/ui';

defineProps<{ title: string; settings: boolean }>();
</script>

<template>
    <AdminLayout :title="title">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem v-if="settings" href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>{{ title }}</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs v-if="settings" />

        <Text variant="subtle">Not available yet.</Text>
    </AdminLayout>
</template>
