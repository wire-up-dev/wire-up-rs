<script setup lang="ts">
import AdminLayout from '@/layouts/AdminLayout.vue';
import {
    Badge,
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Heading,
    Input,
    Table,
    TableCell,
    TableColumn,
    TableColumns,
    TableRow,
    TableRows,
    Text,
} from '@/components/ui';

const rows = [
    { title: 'Home', slug: '/', status: 'Published', updated: '2 hours ago' },
    { title: 'About us', slug: '/about', status: 'Published', updated: 'Yesterday' },
    { title: 'Pricing', slug: '/pricing', status: 'Draft', updated: '3 days ago' },
    { title: 'Contact', slug: '/contact', status: 'Scheduled', updated: 'Last week' },
];
</script>

<template>
    <AdminLayout title="Pages">
        <template #header>
            <Breadcrumbs class="hidden md:flex">
                <BreadcrumbsItem href="/admin">Dashboard</BreadcrumbsItem>
                <BreadcrumbsItem href="/admin/pages">Pages</BreadcrumbsItem>
                <BreadcrumbsItem>About us</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <div class="grid gap-6">
            <div class="flex flex-wrap items-center gap-4">
                <div class="grid gap-1">
                    <Heading size="xl" :level="1">Pages</Heading>
                    <Text variant="subtle">Every page on the site, in the order they were created.</Text>
                </div>
                <div class="flex-1" />
                <Input placeholder="Search pages" icon="magnifying-glass" size="sm" class="w-56" />
                <Button variant="primary" icon="plus" size="sm">New page</Button>
            </div>

            <Table>
                <TableColumns>
                    <TableColumn>Title</TableColumn>
                    <TableColumn>Slug</TableColumn>
                    <TableColumn>Status</TableColumn>
                    <TableColumn>Updated</TableColumn>
                </TableColumns>
                <TableRows>
                    <TableRow v-for="row in rows" :key="row.slug">
                        <TableCell variant="strong">{{ row.title }}</TableCell>
                        <TableCell class="font-mono text-xs">{{ row.slug }}</TableCell>
                        <TableCell>
                            <Badge
                                :color="
                                    row.status === 'Published' ? 'green' : row.status === 'Draft' ? 'zinc' : 'amber'
                                "
                                size="sm"
                                >{{ row.status }}</Badge
                            >
                        </TableCell>
                        <TableCell class="whitespace-nowrap">{{ row.updated }}</TableCell>
                    </TableRow>
                </TableRows>
            </Table>
        </div>
    </AdminLayout>
</template>
