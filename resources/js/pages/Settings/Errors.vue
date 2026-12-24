<script setup lang="ts">
import FilterChip from '@/components/admin/FilterChip.vue';
import { router } from '@inertiajs/vue3';
import { ref, watch } from 'vue';
import BulkBar from '@/components/admin/BulkBar.vue';
import EmptyState from '@/components/admin/EmptyState.vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import StatusBadge from '@/components/admin/StatusBadge.vue';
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
    Heading,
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
} from '@/components/ui';
import type { Paginator } from '@/components/ui/pagination';

interface ErrorRow {
    id: number;
    type: string;
    message: string;
    where: string;
    occurrences: number;
    last_seen: string;
    resolved: boolean;
}

interface ErrorDetails {
    id: number;
    type: string;
    message: string;
    where: string;
    address: string | null;
    user: string | null;
    occurrences: number;
    first_seen: string;
    last_seen: string;
    version: string;
    resolved: string | null;
    resolver: string | null;
    trace: string[];
    prompt: string;
}

interface Filters {
    q: string;
    status: string;
}

const props = defineProps<{
    errors: Paginator<ErrorRow>;
    filters: Filters;
    viewing: ErrorDetails | null;
}>();

const base = '/admin/settings/errors';
const search = ref(props.filters.q);
const status = ref(props.filters.status);
const numbers = new Intl.NumberFormat('en-US');

function params(changes: Record<string, string | number> = {}): Record<string, string | number> {
    const query: Record<string, string | number> = {
        q: search.value,
        status: status.value,
        page: props.errors.current_page,
        ...changes,
    };

    return Object.fromEntries(
        Object.entries(query).filter(([key, value]) => value !== '' && !(key === 'page' && value === 1)),
    );
}

function clearAll(): void {
    search.value = '';
    status.value = '';
}

function visit(changes: Record<string, string | number> = {}): void {
    router.get(base, params(changes), { preserveState: true, preserveScroll: true, replace: true });
}

let timer: ReturnType<typeof setTimeout> | undefined;
watch(search, () => {
    clearTimeout(timer);
    timer = setTimeout(() => visit({ page: 1 }), 300);
});
watch(status, () => {
    clear();
    visit({ page: 1 });
});

const { selected, all, some, clear, toggleRow } = useSelection(() => props.errors.data.map((row) => row.id));

function show(id: number): void {
    visit({ error: id });
}

watch(
    () => props.viewing,
    (viewing) => {
        if (viewing) {
            modal('error-details').show();
        } else {
            modal('error-details').close();
        }
    },
    { immediate: true },
);

function closeDetails(): void {
    if (props.viewing) {
        visit();
    }
}

function action(id: number, name: 'resolve' | 'reopen'): void {
    router.post(`${base}/${id}/${name}`, {}, { preserveScroll: true, preserveState: true });
}

function bulk(name: string): void {
    router.post(`${base}/bulk`, { action: name, ids: selected.value }, { preserveScroll: true, onSuccess: clear });
}

function deleteSelected(): void {
    router.post(
        `${base}/bulk`,
        { action: 'delete', ids: selected.value },
        { preserveScroll: true, onSuccess: clear, onFinish: () => modal('bulk-delete').close() },
    );
}

const deletingId = ref<number | null>(null);

function confirmDelete(id: number): void {
    deletingId.value = id;
    modal('delete-error').show();
}

function destroy(): void {
    if (deletingId.value === null) {
        return;
    }

    router.delete(`${base}/${deletingId.value}`, {
        preserveScroll: true,
        onFinish: () => modal('delete-error').close(),
    });
}

const copied = ref(false);

async function copyForAi(): Promise<void> {
    if (!props.viewing) {
        return;
    }

    await navigator.clipboard.writeText(props.viewing.prompt);
    copied.value = true;
    setTimeout(() => (copied.value = false), 1600);
}
</script>

<template>
    <AdminLayout title="Error log">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>Error log</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <div class="grid gap-6">
            <div v-if="selected.length === 0" class="flex flex-wrap items-center gap-3">
                <Dropdown>
                    <template #trigger>
                        <Button size="sm" icon="funnel" icon-variant="outline" class="shrink-0">Filter</Button>
                    </template>
                    <Menu>
                        <MenuRadioGroup v-model="status" heading="Status">
                            <MenuRadio value="">Unresolved</MenuRadio>
                            <MenuRadio value="resolved">Resolved</MenuRadio>
                            <MenuRadio value="all">All errors</MenuRadio>
                        </MenuRadioGroup>
                    </Menu>
                </Dropdown>
                <FilterChip v-if="status !== ''" @click="status = ''">{{
                    status === 'resolved' ? 'Resolved' : 'All errors'
                }}</FilterChip>

                <Input
                    v-model="search"
                    aria-label="Search errors"
                    icon="magnifying-glass"
                    size="sm"
                    placeholder="Search..."
                    clearable
                    class="ms-auto min-w-40 flex-1 sm:w-52 sm:flex-none"
                />
            </div>

            <BulkBar v-else :count="selected.length" @clear="clear">
                <MenuItem icon="check-circle" @select="bulk('resolve')">Resolve</MenuItem>
                <MenuItem icon="arrow-path" @select="bulk('reopen')">Reopen</MenuItem>
                <MenuSeparator />
                <MenuItem icon="trash" variant="danger" @select="modal('bulk-delete').show()">Delete</MenuItem>
            </BulkBar>

            <Table :paginate="errors">
                <TableColumns>
                    <TableColumn class="w-11 ps-3!">
                        <Checkbox v-model="all" :indeterminate="some" aria-label="Select all" />
                    </TableColumn>
                    <TableColumn class="w-full">Error</TableColumn>
                    <TableColumn class="text-end max-md:hidden">Occurrences</TableColumn>
                    <TableColumn class="whitespace-nowrap max-md:hidden">Last seen</TableColumn>
                    <TableColumn class="max-md:hidden">Status</TableColumn>
                    <TableColumn class="w-12" />
                </TableColumns>
                <TableRows>
                    <TableRow
                        v-for="row in errors.data"
                        :key="row.id"
                        :class="selected.includes(row.id) ? 'bg-zinc-50 dark:bg-zinc-900' : undefined"
                        @dblclick="toggleRow($event, row.id)"
                        @mousedown="$event.detail > 1 && $event.preventDefault()"
                    >
                        <TableCell class="ps-3!">
                            <Checkbox v-model="selected" :value="row.id" :aria-label="`Select ${row.type}`" />
                        </TableCell>
                        <TableCell class="max-w-0">
                            <button
                                type="button"
                                class="relative block max-w-full touch-target-y text-start"
                                @click="show(row.id)"
                            >
                                <Text variant="strong" class="truncate hover:underline"
                                    >{{ row.type }}: {{ row.message }}</Text
                                >
                                <Text size="sm" class="truncate font-mono">{{ row.where }}</Text>
                            </button>
                            <RowDetails>
                                <StatusBadge v-if="row.resolved" color="green">Resolved</StatusBadge>
                                <StatusBadge v-else color="red">Unresolved</StatusBadge>
                                <span>{{ row.last_seen }}</span>
                            </RowDetails>
                        </TableCell>
                        <TableCell class="text-end tabular-nums max-md:hidden">{{
                            numbers.format(row.occurrences)
                        }}</TableCell>
                        <TableCell class="whitespace-nowrap max-md:hidden">{{ row.last_seen }}</TableCell>
                        <TableCell class="max-md:hidden">
                            <StatusBadge v-if="row.resolved" color="green">Resolved</StatusBadge>
                            <StatusBadge v-else color="red">Unresolved</StatusBadge>
                        </TableCell>
                        <TableCell align="end">
                            <Dropdown align="end">
                                <template #trigger>
                                    <Button
                                        variant="ghost"
                                        size="sm"
                                        icon="ellipsis-horizontal"
                                        square
                                        :aria-label="`Actions for ${row.type}`"
                                    />
                                </template>
                                <Menu>
                                    <MenuItem icon="eye" @select="show(row.id)">View details</MenuItem>
                                    <MenuItem v-if="row.resolved" icon="arrow-path" @select="action(row.id, 'reopen')"
                                        >Reopen</MenuItem
                                    >
                                    <MenuItem v-else icon="check-circle" @select="action(row.id, 'resolve')"
                                        >Resolve</MenuItem
                                    >
                                    <MenuSeparator />
                                    <MenuItem icon="trash" variant="danger" @select="confirmDelete(row.id)"
                                        >Delete</MenuItem
                                    >
                                </Menu>
                            </Dropdown>
                        </TableCell>
                    </TableRow>
                </TableRows>
            </Table>
            <EmptyState
                v-if="errors.data.length === 0"
                :icon="filters.status === '' && filters.q === '' ? 'check-circle' : 'bug-ant'"
                :heading="filters.status === '' && filters.q === '' ? 'No unresolved errors' : 'Nothing matches'"
                :text="
                    filters.status === '' && filters.q === '' ? 'Errors the site runs into show up here.' : undefined
                "
                :filtered="filters.status !== '' || filters.q !== ''"
                @clear="clearAll"
            />
        </div>

        <Modal label="Error details" name="error-details" class="w-full md:max-w-3xl" @close="closeDetails">
            <div v-if="viewing" class="space-y-6">
                <div class="space-y-2 pe-8">
                    <div class="flex items-center gap-2">
                        <StatusBadge v-if="viewing.resolved" color="green">Resolved</StatusBadge>
                        <StatusBadge v-else color="red">Unresolved</StatusBadge>
                        <Text size="sm" class="font-mono">{{ viewing.type }}</Text>
                    </div>
                    <Heading size="lg" class="break-words whitespace-pre-line">{{ viewing.message }}</Heading>
                </div>

                <dl class="grid grid-cols-[auto_1fr] gap-x-6 gap-y-2 text-sm">
                    <dt class="text-zinc-500 dark:text-zinc-300">Where</dt>
                    <dd class="font-mono break-all">{{ viewing.where }}</dd>
                    <dt class="text-zinc-500 dark:text-zinc-300">Last address</dt>
                    <dd class="break-all">{{ viewing.address ?? 'Command line or queue' }}</dd>
                    <dt class="text-zinc-500 dark:text-zinc-300">Signed in</dt>
                    <dd>{{ viewing.user ?? 'No' }}</dd>
                    <dt class="text-zinc-500 dark:text-zinc-300">Occurrences</dt>
                    <dd>{{ numbers.format(viewing.occurrences) }}</dd>
                    <dt class="text-zinc-500 dark:text-zinc-300">First seen</dt>
                    <dd>{{ viewing.first_seen }}</dd>
                    <dt class="text-zinc-500 dark:text-zinc-300">Last seen</dt>
                    <dd>{{ viewing.last_seen }}</dd>
                    <dt class="text-zinc-500 dark:text-zinc-300">Version</dt>
                    <dd>{{ viewing.version }}</dd>
                    <template v-if="viewing.resolved">
                        <dt class="text-zinc-500 dark:text-zinc-300">Resolved</dt>
                        <dd>{{ viewing.resolved }}{{ viewing.resolver ? ` · ${viewing.resolver}` : '' }}</dd>
                    </template>
                </dl>

                <div v-if="viewing.trace.length > 0" class="space-y-2">
                    <Heading>Stack trace</Heading>
                    <pre
                        class="max-h-72 overflow-auto rounded-lg bg-zinc-100 p-3 font-mono text-xs leading-relaxed dark:bg-zinc-900"
                        >{{ viewing.trace.join('\n') }}</pre>
                </div>

                <div class="flex gap-2">
                    <Button variant="ghost" icon="trash" @click="confirmDelete(viewing.id)">Delete</Button>
                    <Spacer />
                    <Button icon="clipboard-document" @click="copyForAi">{{
                        copied ? 'Copied' : 'Copy for AI'
                    }}</Button>
                    <Button v-if="viewing.resolved" icon="arrow-path" @click="action(viewing.id, 'reopen')"
                        >Reopen</Button
                    >
                    <Button v-else variant="primary" icon="check" @click="action(viewing.id, 'resolve')"
                        >Resolve</Button
                    >
                </div>
            </div>
        </Modal>

        <Modal name="bulk-delete" heading="Delete the selected errors?" class="min-w-88">
            <Text>They are removed from the log. If one happens again it is logged as new.</Text>
            <div class="mt-6 flex gap-3">
                <Spacer />
                <ModalClose>
                    <Button variant="ghost">Cancel</Button>
                </ModalClose>
                <Button variant="danger" @click="deleteSelected">Delete</Button>
            </div>
        </Modal>

        <Modal name="delete-error" heading="Delete error" class="min-w-88">
            <Text>It is removed from the log. If it happens again it is logged as new.</Text>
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
