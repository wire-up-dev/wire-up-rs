<script setup lang="ts">
import FilterChip from '@/components/admin/FilterChip.vue';
import { router, useForm } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';
import EmptyState from '@/components/admin/EmptyState.vue';
import RowDetails from '@/components/admin/RowDetails.vue';
import StatusBadge from '@/components/admin/StatusBadge.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { modal } from '@/lib/modals';
import { toast } from '@/lib/toast';
import {
    Avatar,
    Badge,
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Callout,
    Dropdown,
    Input,
    Menu,
    MenuItem,
    MenuRadio,
    MenuRadioGroup,
    MenuSeparator,
    Modal,
    ModalTrigger,
    Select,
    SelectOption,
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

interface UserRow {
    id: number;
    name: string;
    email: string;
    photo_url: string | null;
    role: string | null;
    active: boolean;
    signed_in: boolean;
    invited: boolean;
    last_seen: string;
    can_manage: boolean;
    can_impersonate: boolean;
}

const props = defineProps<{
    users: Paginator<UserRow>;
    filters: { q: string; status: string; sort: string; direction: 'asc' | 'desc' };
    roles: { id: number; name: string; access: string }[];
    default_role_id: number | null;
    mail_configured: boolean;
    can_create: boolean;
}>();

function accountStatus(row: { active: boolean; signed_in: boolean; invited: boolean }) {
    if (!row.active) {
        return { label: 'Disabled', color: 'zinc' };
    }
    if (row.signed_in) {
        return { label: 'Active', color: 'green' };
    }

    return row.invited ? { label: 'Invited', color: 'sky' } : { label: 'Not invited yet', color: 'amber' };
}

const filtered = computed(() => props.filters.q !== '' || props.filters.status !== '');

const search = ref(props.filters.q);
const status = ref(props.filters.status);

function clearAll(): void {
    search.value = '';
    status.value = '';
}

function visit(changes: Partial<typeof props.filters>): void {
    const query = { ...props.filters, q: search.value, status: status.value, ...changes };
    const params = Object.fromEntries(Object.entries(query).filter(([, value]) => value !== ''));

    router.get('/admin/users', params, { preserveState: true, preserveScroll: true, replace: true });
}

let timer: ReturnType<typeof setTimeout> | undefined;
watch(search, () => {
    clearTimeout(timer);
    timer = setTimeout(() => visit({}), 300);
});
watch(status, () => visit({}));

function sortBy(column: string): void {
    const direction = props.filters.sort === column && props.filters.direction === 'asc' ? 'desc' : 'asc';
    visit({ sort: column, direction });
}

const form = useForm('post', '/admin/users', { name: '', email: '', role_id: props.default_role_id });

function invite(): void {
    form.submit({
        preserveScroll: true,
        onSuccess: () => {
            form.reset();
            modal('add-new').close();
        },
    });
}

function toggle(user: UserRow, undoing = false): void {
    router.post(
        `/admin/users/${user.id}/toggle`,
        {},
        {
            preserveScroll: true,
            onSuccess: ({ props: next }) => {
                const shown = (next.users as Paginator<UserRow> | undefined)?.data.find((row) => row.id === user.id);

                if (shown?.active === user.active) {
                    return;
                }

                toast({
                    text: user.active ? `${user.name} can no longer sign in.` : `${user.name} can sign in again.`,
                    variant: 'success',
                    duration: 6000,
                    ...(undoing
                        ? {}
                        : { action: { label: 'Undo', run: () => toggle({ ...user, active: !user.active }, true) } }),
                });
            },
        },
    );
}

function sendInvitation(user: UserRow): void {
    router.post(`/admin/users/${user.id}/invitation`, {}, { preserveScroll: true });
}

function impersonate(user: UserRow): void {
    router.post(`/admin/users/${user.id}/impersonate`);
}
</script>

<template>
    <AdminLayout title="Users">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem>Users</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <div class="grid gap-6">
            <div class="flex flex-wrap items-center gap-3">
                <ModalTrigger v-if="can_create" name="add-new">
                    <Button variant="primary" size="sm" icon="plus" icon-variant="outline">Add</Button>
                </ModalTrigger>

                <Dropdown>
                    <template #trigger>
                        <Button size="sm" icon="funnel" icon-variant="outline">Filter</Button>
                    </template>
                    <Menu>
                        <MenuRadioGroup v-model="status" heading="Status">
                            <MenuRadio value="">All</MenuRadio>
                            <MenuRadio value="active">Active</MenuRadio>
                            <MenuRadio value="disabled">Disabled</MenuRadio>
                        </MenuRadioGroup>
                        <template v-if="status !== ''">
                            <MenuSeparator />
                            <MenuItem icon="x-mark" @select="status = ''">Clear filters</MenuItem>
                        </template>
                    </Menu>
                </Dropdown>
                <FilterChip v-if="status !== ''" @click="status = ''">
                    {{ status === 'active' ? 'Active' : 'Disabled' }}
                </FilterChip>

                <Input
                    v-model="search"
                    aria-label="Search users"
                    icon="magnifying-glass"
                    size="sm"
                    placeholder="Search..."
                    clearable
                    class="ms-auto min-w-40 flex-1 sm:w-52 sm:flex-none"
                />
            </div>

            <Table :paginate="users" scroll>
                <TableColumns>
                    <TableColumn
                        class="w-full"
                        sortable
                        :sorted="filters.sort === 'name'"
                        :direction="filters.direction"
                        @sort="sortBy('name')"
                        >Name</TableColumn
                    >
                    <TableColumn class="max-md:hidden">Role</TableColumn>
                    <TableColumn class="max-md:hidden">Status</TableColumn>
                    <TableColumn
                        class="whitespace-nowrap max-md:hidden"
                        sortable
                        :sorted="filters.sort === 'last_seen_at'"
                        :direction="filters.direction"
                        @sort="sortBy('last_seen_at')"
                        >Last login</TableColumn
                    >
                    <TableColumn class="w-10" />
                </TableColumns>
                <TableRows>
                    <TableRow v-for="row in users.data" :key="row.id" tappable>
                        <TableCell class="max-w-0">
                            <component
                                :is="row.can_manage ? 'a' : 'div'"
                                :href="row.can_manage ? `/admin/users/${row.id}/edit` : undefined"
                                class="flex min-w-0 items-center gap-3"
                            >
                                <Avatar :src="row.photo_url" :name="row.name" />
                                <div class="min-w-0">
                                    <Text
                                        variant="strong"
                                        :class="row.can_manage ? 'truncate hover:underline' : 'truncate'"
                                        >{{ row.name }}</Text
                                    >
                                    <Text class="truncate">{{ row.email }}</Text>
                                    <RowDetails>
                                        <StatusBadge :color="accountStatus(row).color">{{
                                            accountStatus(row).label
                                        }}</StatusBadge>
                                        <span>{{ row.role }}</span>
                                        <span>{{ row.last_seen }}</span>
                                    </RowDetails>
                                </div>
                            </component>
                        </TableCell>
                        <TableCell class="whitespace-nowrap max-md:hidden">{{ row.role }}</TableCell>
                        <TableCell class="max-md:hidden">
                            <StatusBadge :color="accountStatus(row).color">{{ accountStatus(row).label }}</StatusBadge>
                        </TableCell>
                        <TableCell class="whitespace-nowrap max-md:hidden">{{ row.last_seen }}</TableCell>
                        <TableCell align="end">
                            <Dropdown v-if="row.can_manage" align="end">
                                <template #trigger>
                                    <Button
                                        variant="ghost"
                                        size="sm"
                                        icon="ellipsis-horizontal"
                                        square
                                        :aria-label="`Actions for ${row.name}`"
                                    />
                                </template>
                                <Menu>
                                    <MenuItem icon="pencil" :href="`/admin/users/${row.id}/edit`">Edit</MenuItem>
                                    <MenuItem
                                        v-if="row.active && !row.signed_in"
                                        icon="envelope"
                                        @select="sendInvitation(row)"
                                        >{{ row.invited ? 'Resend invitation' : 'Send invitation' }}</MenuItem
                                    >
                                    <MenuItem
                                        v-if="row.can_impersonate"
                                        icon="arrow-right-end-on-rectangle"
                                        @select="impersonate(row)"
                                        >Log in as</MenuItem
                                    >
                                    <MenuSeparator />
                                    <MenuItem v-if="row.active" icon="no-symbol" variant="danger" @select="toggle(row)"
                                        >Disable</MenuItem
                                    >
                                    <MenuItem v-else icon="check-circle" icon-variant="outline" @select="toggle(row)"
                                        >Enable</MenuItem
                                    >
                                </Menu>
                            </Dropdown>
                        </TableCell>
                    </TableRow>
                </TableRows>
            </Table>
            <EmptyState
                v-if="users.data.length === 0"
                icon="users"
                :heading="filtered ? 'Nothing matches' : 'No users yet'"
                :filtered="filtered"
                @clear="clearAll"
            />
        </div>

        <Modal name="add-new" heading="Add a new user" class="md:w-96">
            <Callout
                v-if="!mail_configured"
                variant="warning"
                icon="exclamation-triangle"
                class="mb-6"
                text="No email provider is set up, so the invitation cannot be emailed yet. You can still add the user and send the invitation later from their profile."
            />
            <form class="grid gap-6" @submit.prevent="invite">
                <Input
                    v-model="form.name"
                    label="Name"
                    badge="Required"
                    :error="form.errors.name"
                    autofocus
                    @blur="form.validate('name')"
                />
                <Input
                    v-model="form.email"
                    label="Email"
                    badge="Required"
                    :error="form.errors.email"
                    @blur="form.validate('email')"
                />
                <Select
                    v-model="form.role_id"
                    label="Role"
                    badge="Required"
                    :description="roles.find((role) => role.id === Number(form.role_id))?.access"
                    :error="form.errors.role_id"
                >
                    <SelectOption v-for="role in roles" :key="role.id" :value="role.id">{{ role.name }}</SelectOption>
                </Select>
                <div class="flex">
                    <Spacer />
                    <Button type="submit" variant="primary" :loading="form.processing">{{
                        mail_configured ? 'Send invite' : 'Add user'
                    }}</Button>
                </div>
            </form>
        </Modal>
    </AdminLayout>
</template>
