<script setup lang="ts">
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import MailIntegration from '@/components/admin/integrations/MailIntegration.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { Breadcrumbs, BreadcrumbsItem } from '@/components/ui';

defineProps<{
    mail: InstanceType<typeof MailIntegration>['$props']['mail'];
    can_edit: boolean;
}>();
</script>

<template>
    <AdminLayout title="App Integrations">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>App Integrations</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <div class="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
            <MailIntegration :mail="mail" :can-edit="can_edit" />
        </div>
    </AdminLayout>
</template>
