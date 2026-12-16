<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { ref, watch } from 'vue';
import EmptyState from '@/components/admin/EmptyState.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { modal } from '@/lib/modals';
import {
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Dropdown,
    Input,
    Menu,
    MenuItem,
    MenuSeparator,
    Modal,
    ModalClose,
    ModalTrigger,
    Spacer,
    Table,
    TableCell,
    TableColumn,
    TableColumns,
    TableRow,
    TableRows,
    Text,
} from '@/components/ui';
import type { Paginator } from '@/components/ui/pagination';

interface CategoryRow {
    id: number;
    name: string;
    used: number;
    updated_at: string;
}

const props = defineProps<{
    categories: Paginator<CategoryRow>;
    filters: { q: string; sort: string; direction: 'asc' | 'desc' };
    can: { create: boolean; edit: boolean; delete: boolean };
}>();

const search = ref(props.filters.q);

function visit(changes: Partial<typeof props.filters>): void {
    const query = { ...props.filters, q: search.value, ...changes };
    const params = Object.fromEntries(Object.entries(query).filter(([, value]) => value !== ''));

    router.get('/admin/categories', params, { preserveState: true, preserveScroll: true, replace: true });
}

let timer: ReturnType<typeof setTimeout> | undefined;
watch(search, () => {
    clearTimeout(timer);
    timer = setTimeout(() => visit({}), 300);
});

function sortBy(column: string): void {
    const direction = props.filters.sort === column && props.filters.direction === 'asc' ? 'desc' : 'asc';
    visit({ sort: column, direction });
}

const form = useForm({ name: '' });

function create(): void {
    form.post('/admin/categories');
}

const deleting = ref<CategoryRow | null>(null);

function confirmDelete(row: CategoryRow): void {
    deleting.value = row;
    modal('confirm-delete').show();
}

function destroy(): void {
    if (!deleting.value) {
        return;
    }

    router.delete(`/admin/categories/${deleting.value.id}`, {
        preserveScroll: true,
        onSuccess: () => modal('confirm-delete').close(),
    });
}
</script>

<template>
    <AdminLayout title="Categories">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem>Categories</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <div class="grid gap-6">
            <div class="flex items-center gap-3">
                <ModalTrigger v-if="can.create" name="add-new">
                    <Button variant="primary" size="sm" icon="plus" icon-variant="outline" class="shrink-0">Add</Button>
                </ModalTrigger>

                <Input
                    v-model="search"
                    icon="magnifying-glass"
                    size="sm"
                    placeholder="Search..."
                    clearable
                    class="ms-auto min-w-40 flex-1 sm:w-52 sm:flex-none"
                />
            </div>

            <Table :paginate="categories" scroll class="md:[&_table]:table-fixed">
                <TableColumns>
                    <TableColumn
                        sortable
                        :sorted="filters.sort === 'name'"
                        :direction="filters.direction"
                        @sort="sortBy('name')"
                        >Name</TableColumn
                    >
                    <TableColumn class="w-24">Used</TableColumn>
                    <TableColumn
                        class="w-1/6"
                        sortable
                        :sorted="filters.sort === 'updated_at'"
                        :direction="filters.direction"
                        @sort="sortBy('updated_at')"
                        >Last updated</TableColumn
                    >
                    <TableColumn class="w-12" />
                </TableColumns>
                <TableRows>
                    <TableRow v-for="row in categories.data" :key="row.id">
                        <TableCell>
                            <component
                                :is="can.edit ? 'a' : 'div'"
                                :href="can.edit ? `/admin/categories/${row.id}/edit` : undefined"
                                class="flex min-w-0 items-center gap-2"
                            >
                                <Text variant="strong" :class="can.edit ? 'truncate hover:underline' : 'truncate'">{{
                                    row.name !== '' ? row.name : 'Untitled'
                                }}</Text>
                            </component>
                        </TableCell>
                        <TableCell>{{ row.used }}</TableCell>
                        <TableCell class="whitespace-nowrap">{{ row.updated_at }}</TableCell>
                        <TableCell align="end">
                            <Dropdown v-if="can.edit || can.delete" align="end">
                                <template #trigger>
                                    <Button variant="ghost" size="sm" icon="ellipsis-horizontal" square />
                                </template>
                                <Menu>
                                    <MenuItem v-if="can.edit" icon="pencil" :href="`/admin/categories/${row.id}/edit`"
                                        >Edit</MenuItem
                                    >
                                    <template v-if="can.delete">
                                        <MenuSeparator v-if="can.edit" />
                                        <MenuItem icon="trash" variant="danger" @select="confirmDelete(row)"
                                            >Delete</MenuItem
                                        >
                                    </template>
                                </Menu>
                            </Dropdown>
                        </TableCell>
                    </TableRow>
                </TableRows>
            </Table>
            <EmptyState
                v-if="categories.data.length === 0"
                icon="tag"
                :heading="filters.q !== '' ? 'Nothing matches' : 'No categories yet'"
                :text="filters.q !== '' ? 'Try another search.' : 'Group pages and records by topic.'"
            >
                <Button
                    v-if="filters.q === '' && can.create"
                    variant="primary"
                    icon="plus"
                    @click="modal('add-new').show()"
                >
                    Add category
                </Button>
            </EmptyState>
        </div>

        <Modal v-if="can.create" name="add-new" heading="Add a new category" class="md:w-96">
            <form class="grid gap-6" @submit.prevent="create">
                <Input v-model="form.name" label="Name" badge="Required" :error="form.errors.name" autofocus />
                <div class="flex">
                    <Spacer />
                    <Button type="submit" variant="primary" :loading="form.processing">Create</Button>
                </div>
            </form>
        </Modal>

        <Modal name="confirm-delete" heading="Confirm delete" class="min-w-88">
            <Text>
                Are you sure you want to delete "<span class="text-black dark:text-white">{{ deleting?.name }}</span>" ?
            </Text>
            <Text>This action cannot be reversed.</Text>
            <div class="mt-6 flex gap-3">
                <Spacer />
                <ModalClose>
                    <Button>No, Keep it.</Button>
                </ModalClose>
                <Button variant="danger" @click="destroy">Yes, Delete it!</Button>
            </div>
        </Modal>
    </AdminLayout>
</template>
