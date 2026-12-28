<script setup lang="ts">
import FilterChip from '@/components/admin/FilterChip.vue';
import { router } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';
import BulkBar from '@/components/admin/BulkBar.vue';
import EmptyState from '@/components/admin/EmptyState.vue';
import RowDetails from '@/components/admin/RowDetails.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { modal } from '@/lib/modals';
import { useSelection } from '@/lib/selection';
import {
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Checkbox,
    Dropdown,
    Icon,
    Input,
    Menu,
    MenuItem,
    MenuRadio,
    MenuRadioGroup,
    MenuSeparator,
    Modal,
    ModalClose,
    Spacer,
    Table,
    TableCell,
    TableColumn,
    TableColumns,
    TableRow,
    TableRows,
    Text,
    Tooltip,
} from '@/components/ui';
import type { Paginator } from '@/components/ui/pagination';

interface SubmissionRow {
    id: number;
    name: string | null;
    email: string | null;
    form_name: string | null;
    summary: string;
    read: boolean;
    replied: boolean;
    can_reply: boolean;
    created_at: string;
}

interface Filters {
    q: string;
    status: string;
    sort: string;
    direction: 'asc' | 'desc';
}

const props = defineProps<{
    submissions: Paginator<SubmissionRow>;
    filters: Filters;
    can: { delete: boolean };
}>();

const filtered = computed(() => props.filters.q !== '' || props.filters.status !== '');

const base = '/admin/inbox';

const statuses: Record<string, string> = {
    unread: 'Unread',
    read: 'Read',
    'not-replied': 'Not replied',
    replied: 'Replied',
};

const search = ref(props.filters.q);
const status = ref(props.filters.status);

function params(changes: Partial<Filters> = {}): Record<string, string> {
    const query: Record<string, string> = { ...props.filters, q: search.value, status: status.value, ...changes };

    return Object.fromEntries(Object.entries(query).filter(([, value]) => value !== ''));
}

function clearAll(): void {
    search.value = '';
    status.value = '';
}

function visit(changes: Partial<Filters> = {}): void {
    router.get(base, params(changes), { preserveState: true, preserveScroll: true, replace: true });
}

let timer: ReturnType<typeof setTimeout> | undefined;
watch(search, () => {
    clearTimeout(timer);
    timer = setTimeout(() => visit(), 300);
});
watch(status, () => visit());

function sortBy(column: string): void {
    const direction = props.filters.sort === column && props.filters.direction === 'asc' ? 'desc' : 'asc';
    visit({ sort: column, direction });
}

const { selected, all, some, clear, toggleRow } = useSelection(() => props.submissions.data.map((row) => row.id));

function exportCsv(): void {
    const query = new URLSearchParams(params());

    for (const id of selected.value) {
        query.append('ids[]', String(id));
    }

    window.location.href = `${base}/export?${query.toString()}`;
}

function toggleRead(row: SubmissionRow): void {
    router.post(`${base}/${row.id}/read`, {}, { preserveScroll: true });
}

function toggleReplied(row: SubmissionRow): void {
    router.post(`${base}/${row.id}/replied`, {}, { preserveScroll: true });
}

function bulk(action: string): void {
    router.post(`${base}/bulk`, { action, ids: selected.value }, { preserveScroll: true, onSuccess: clear });
}

function deleteSelected(): void {
    router.post(
        `${base}/bulk`,
        { action: 'delete', ids: selected.value },
        { preserveScroll: true, onSuccess: clear, onFinish: () => modal('bulk-delete').close() },
    );
}

const deleting = ref<SubmissionRow | null>(null);

function confirmDelete(row: SubmissionRow): void {
    deleting.value = row;
    modal('delete-submission').show();
}

function destroy(): void {
    if (!deleting.value) {
        return;
    }

    router.delete(`${base}/${deleting.value.id}`, {
        preserveScroll: true,
        onFinish: () => modal('delete-submission').close(),
    });
}
</script>

<template>
    <AdminLayout title="Inbox">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem>Inbox</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <div class="grid gap-6">
            <div v-if="selected.length === 0" class="flex flex-wrap items-center gap-3">
                <Dropdown>
                    <template #trigger>
                        <Button size="sm" icon="funnel" icon-variant="outline" class="shrink-0">Filter</Button>
                    </template>
                    <Menu>
                        <MenuRadioGroup v-model="status" heading="Status">
                            <MenuRadio value="">All</MenuRadio>
                            <MenuRadio v-for="(label, value) in statuses" :key="value" :value="value">{{
                                label
                            }}</MenuRadio>
                        </MenuRadioGroup>
                        <template v-if="status !== ''">
                            <MenuSeparator />
                            <MenuItem icon="x-mark" @select="status = ''">Clear filters</MenuItem>
                        </template>
                    </Menu>
                </Dropdown>
                <FilterChip v-if="status !== ''" @click="status = ''">{{ statuses[status] }}</FilterChip>

                <Input
                    v-model="search"
                    aria-label="Search messages"
                    icon="magnifying-glass"
                    size="sm"
                    placeholder="Search..."
                    clearable
                    class="ms-auto min-w-40 flex-1 sm:w-52 sm:flex-none"
                />
                <Button size="sm" icon="arrow-down-tray" icon-variant="outline" class="shrink-0" @click="exportCsv"
                    >Export</Button
                >
            </div>

            <BulkBar v-else :count="selected.length" @clear="clear">
                <MenuItem icon="envelope-open" @select="bulk('read')">Mark as read</MenuItem>
                <MenuItem icon="envelope" @select="bulk('unread')">Mark as unread</MenuItem>
                <MenuItem icon="arrow-uturn-left" @select="bulk('replied')">Mark as replied</MenuItem>
                <MenuItem icon="arrow-down-tray" @select="exportCsv">Export</MenuItem>
                <template v-if="can.delete">
                    <MenuSeparator />
                    <MenuItem icon="trash" variant="danger" @select="modal('bulk-delete').show()">Delete</MenuItem>
                </template>
            </BulkBar>

            <Table :paginate="submissions" scroll>
                <TableColumns>
                    <TableColumn class="w-11 ps-3!">
                        <Checkbox v-model="all" :indeterminate="some" aria-label="Select all" />
                    </TableColumn>
                    <TableColumn class="w-6" />
                    <TableColumn
                        class="w-full md:w-1/2 md:min-w-40"
                        sortable
                        :sorted="filters.sort === 'name'"
                        :direction="filters.direction"
                        @sort="sortBy('name')"
                        >Name</TableColumn
                    >
                    <TableColumn
                        class="w-1/2 min-w-48 max-md:hidden"
                        sortable
                        :sorted="filters.sort === 'email'"
                        :direction="filters.direction"
                        @sort="sortBy('email')"
                        >Email</TableColumn
                    >
                    <TableColumn class="max-md:hidden">Form</TableColumn>
                    <TableColumn
                        class="whitespace-nowrap max-md:hidden"
                        sortable
                        :sorted="filters.sort === 'created_at'"
                        :direction="filters.direction"
                        @sort="sortBy('created_at')"
                        >Added on</TableColumn
                    >
                    <TableColumn class="w-12" />
                </TableColumns>
                <TableRows>
                    <TableRow
                        v-for="row in submissions.data"
                        :key="row.id"
                        :tappable="selected.length === 0"
                        :class="selected.includes(row.id) ? 'bg-zinc-50 dark:bg-zinc-900' : undefined"
                        @dblclick="toggleRow($event, row.id)"
                        @mousedown="$event.detail > 1 && $event.preventDefault()"
                    >
                        <TableCell class="ps-3!">
                            <Checkbox
                                v-model="selected"
                                :value="row.id"
                                :aria-label="`Select ${row.name ?? row.email ?? 'Unknown'}`"
                            />
                        </TableCell>
                        <TableCell>
                            <Tooltip v-if="!row.read" content="Unread">
                                <span
                                    class="inline-block size-2 rounded-full bg-sky-500"
                                    role="img"
                                    aria-label="Unread"
                                />
                            </Tooltip>
                            <Tooltip v-else-if="row.replied" content="Replied">
                                <span class="inline-flex text-zinc-400" role="img" aria-label="Replied">
                                    <Icon name="arrow-uturn-left" variant="micro" />
                                </span>
                            </Tooltip>
                        </TableCell>
                        <TableCell class="max-w-0">
                            <a :href="`${base}/${row.id}`" class="relative block min-w-0 touch-target-y">
                                <Text
                                    :variant="row.read ? 'default' : 'strong'"
                                    :class="['truncate hover:underline', !row.read && 'font-medium']"
                                    :title="row.name ?? row.email ?? undefined"
                                    >{{ row.name ?? row.email ?? 'Unknown' }}</Text
                                >
                                <Text v-if="row.summary" size="sm" variant="subtle" class="truncate" data-summary>{{
                                    row.summary
                                }}</Text>
                            </a>
                            <RowDetails>
                                <span v-if="!row.summary" class="min-w-0 truncate">{{
                                    row.name ? (row.email ?? row.form_name) : row.form_name
                                }}</span>
                                <span>{{ row.created_at }}</span>
                            </RowDetails>
                        </TableCell>
                        <TableCell class="max-w-0 truncate max-md:hidden" :title="row.email ?? undefined">{{
                            row.email ?? '—'
                        }}</TableCell>
                        <TableCell class="whitespace-nowrap max-md:hidden">{{ row.form_name ?? '—' }}</TableCell>
                        <TableCell class="whitespace-nowrap max-md:hidden">{{ row.created_at }}</TableCell>
                        <TableCell align="end">
                            <Dropdown align="end">
                                <template #trigger>
                                    <Button
                                        variant="ghost"
                                        size="sm"
                                        icon="ellipsis-horizontal"
                                        square
                                        :aria-label="`Actions for ${row.name ?? row.email ?? 'Unknown'}`"
                                    />
                                </template>
                                <Menu>
                                    <MenuItem icon="eye" :href="`${base}/${row.id}`">View</MenuItem>
                                    <MenuItem
                                        :icon="row.read ? 'envelope' : 'envelope-open'"
                                        @select="toggleRead(row)"
                                        >{{ row.read ? 'Mark as unread' : 'Mark as read' }}</MenuItem
                                    >
                                    <MenuItem
                                        v-if="row.can_reply"
                                        icon="arrow-uturn-left"
                                        @select="toggleReplied(row)"
                                        >{{ row.replied ? 'Mark as not replied' : 'Mark as replied' }}</MenuItem
                                    >
                                    <template v-if="can.delete">
                                        <MenuSeparator />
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
                v-if="submissions.data.length === 0"
                icon="inbox"
                :heading="filtered ? 'Nothing matches' : 'No messages yet'"
                :text="filtered ? undefined : 'Form submissions show up here.'"
                help="messages"
                :filtered="filtered"
                @clear="clearAll"
            />
        </div>

        <Modal v-if="can.delete" name="bulk-delete" heading="Delete the selected messages?" class="min-w-88">
            <Text>This cannot be undone.</Text>
            <div class="mt-6 flex gap-3">
                <Spacer />
                <ModalClose>
                    <Button variant="ghost">Cancel</Button>
                </ModalClose>
                <Button variant="danger" @click="deleteSelected">Delete</Button>
            </div>
        </Modal>

        <Modal v-if="can.delete" name="delete-submission" heading="Delete message" class="min-w-88">
            <Text>Are you sure you want to delete this message? This cannot be undone.</Text>
            <div class="mt-6 flex gap-3">
                <Spacer />
                <ModalClose>
                    <Button variant="ghost">Cancel</Button>
                </ModalClose>
                <Button variant="danger" @click="destroy">Delete</Button>
            </div>
        </Modal>
    </AdminLayout>
</template>
