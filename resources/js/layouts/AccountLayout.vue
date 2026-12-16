<script setup lang="ts">
import PillTabs from '@/components/admin/PillTabs.vue';
import BreadcrumbsMenu from '@/components/admin/BreadcrumbsMenu.vue';
import { Breadcrumbs, BreadcrumbsItem } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { ACCOUNT_TABS, useAdmin } from '@/lib/admin';

defineProps<{ title: string }>();

const { url } = useAdmin();
</script>

<template>
    <AdminLayout :title="title">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/account">Account</BreadcrumbsItem>
                <BreadcrumbsItem>{{ title }}</BreadcrumbsItem>
            </Breadcrumbs>
            <BreadcrumbsMenu :title="title" :parent="{ label: 'Account', href: '/admin/account' }" />
        </template>

        <PillTabs :tabs="ACCOUNT_TABS" :url="url" exact />

        <div class="w-full max-w-lg">
            <slot />
        </div>
    </AdminLayout>
</template>
