<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';
import EmptyState from '@/components/admin/EmptyState.vue';
import StatusBadge from '@/components/admin/StatusBadge.vue';
import RowDetails from '@/components/admin/RowDetails.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { modal } from '@/lib/modals';
import { clearErrorsOnChange } from '@/lib/saving';
import {
    Badge,
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Callout,
    Dropdown,
    FieldError,
    Input,
    Menu,
    MenuItem,
    MenuSeparator,
    Modal,
    ModalClose,
    ModalTrigger,
    Select,
    SelectOption,
    Spacer,
    Tab,
    TabGroup,
    TabPanel,
    Table,
    TableCell,
    TableColumn,
    TableColumns,
    TableRow,
    TableRows,
    Tabs,
    Text,
} from '@/components/ui';
import type { Paginator } from '@/components/ui/pagination';

interface RedirectRow {
    id: number;
    from: string;
    to: string;
    status_code: number;
    origin: string | null;
    hits: number;
    last_used: string;
}

interface NotFoundRow {
    id: number;
    path: string;
    referrer: string | null;
    hits: number;
    last_seen: string;
}

interface ImportSummary {
    added: number;
    updated: number;
    skipped: { row: number; from: string; reason: string }[];
}

const props = defineProps<{
    redirects: Paginator<RedirectRow>;
    not_found: Paginator<NotFoundRow>;
    filters: { q: string; tab: string };
    import_summary: ImportSummary | null;
    can_edit: boolean;
}>();

const tab = ref(props.filters.tab);
const search = ref(props.filters.q);

function visit(): void {
    const query = { q: search.value, tab: tab.value === 'redirects' ? '' : tab.value };
    const params = Object.fromEntries(Object.entries(query).filter(([, value]) => value !== ''));

    router.get('/admin/redirects', params, { preserveState: true, preserveScroll: true, replace: true });
}

let timer: ReturnType<typeof setTimeout> | undefined;
watch(search, () => {
    clearTimeout(timer);
    timer = setTimeout(visit, 300);
});
watch(tab, visit);

const summary = ref<ImportSummary | null>(props.import_summary);
watch(
    () => props.import_summary,
    (value) => {
        if (value) {
            summary.value = value;
        }
    },
);

const editingId = ref<number | null>(null);
const form = useForm({ from: '', to: '', status_code: 301 });
clearErrorsOnChange(form, () => form.data());

function openForm(id: number | null, from: string, to: string, statusCode: number): void {
    editingId.value = id;
    form.clearErrors();
    form.from = from;
    form.to = to;
    form.status_code = statusCode;
    modal('redirect-form').show();
}

function save(): void {
    const options = {
        preserveScroll: true,
        onSuccess: () => {
            form.reset();
            modal('redirect-form').close();
        },
    };

    if (editingId.value === null) {
        form.post('/admin/redirects', options);
    } else {
        form.put(`/admin/redirects/${editingId.value}`, options);
    }
}

const deleting = ref<RedirectRow | null>(null);

function confirmDelete(row: RedirectRow): void {
    deleting.value = row;
    modal('delete-redirect').show();
}

function destroy(): void {
    if (!deleting.value) {
        return;
    }

    router.delete(`/admin/redirects/${deleting.value.id}`, {
        preserveScroll: true,
        onSuccess: () => modal('delete-redirect').close(),
    });
}

function dismiss(row: NotFoundRow): void {
    router.delete(`/admin/redirects/not-found/${row.id}`, { preserveScroll: true });
}

const upload = useForm<{ csv: File | null }>({ csv: null });
const fileInput = ref<HTMLInputElement>();

function chooseFile(event: Event): void {
    upload.csv = (event.target as HTMLInputElement).files?.[0] ?? null;
}

function importCsv(): void {
    upload.post('/admin/redirects/import', {
        forceFormData: true,
        preserveScroll: true,
        onSuccess: () => {
            upload.reset();
            if (fileInput.value) {
                fileInput.value.value = '';
            }
            modal('import-redirects').close();
        },
    });
}

const summaryClean = computed(() => summary.value?.skipped.length === 0);
</script>

<template>
    <AdminLayout title="Redirects">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem>Redirects</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <TabGroup v-model="tab">
            <Tabs variant="pills" class="mb-4">
                <Tab name="redirects">Redirects</Tab>
                <Tab name="not-found">Not found</Tab>
            </Tabs>

            <TabPanel name="redirects">
                <div class="grid gap-6">
                    <div class="flex flex-wrap items-center gap-3">
                        <template v-if="can_edit">
                            <Button
                                variant="primary"
                                size="sm"
                                icon="plus"
                                icon-variant="outline"
                                @click="openForm(null, '', '', 301)"
                                >Add</Button
                            >
                            <ModalTrigger name="import-redirects">
                                <Button size="sm" icon="arrow-up-tray" icon-variant="outline">Import CSV</Button>
                            </ModalTrigger>
                        </template>

                        <Input
                            v-model="search"
                            aria-label="Search redirects"
                            icon="magnifying-glass"
                            size="sm"
                            placeholder="Search..."
                            clearable
                            class="ms-auto min-w-40 flex-1 sm:w-52 sm:flex-none"
                        />
                    </div>

                    <Callout
                        v-if="summary"
                        :icon="summaryClean ? 'check-circle' : 'exclamation-triangle'"
                        :variant="summaryClean ? 'success' : 'warning'"
                        :heading="`${summary.added} added, ${summary.updated} updated, ${summary.skipped.length} skipped.`"
                    >
                        <div v-for="skipped in summary.skipped.slice(0, 10)" :key="skipped.row">
                            Line {{ skipped.row }}: {{ skipped.from !== '' ? `${skipped.from} — ` : ''
                            }}{{ skipped.reason }}
                        </div>
                        <template #actions>
                            <Button size="sm" variant="ghost" @click="summary = null">Dismiss</Button>
                        </template>
                    </Callout>
                    <Table :paginate="redirects">
                        <TableColumns>
                            <TableColumn class="w-full md:w-1/2">From</TableColumn>
                            <TableColumn class="w-1/2 max-md:hidden">To</TableColumn>
                            <TableColumn class="max-md:hidden">Type</TableColumn>
                            <TableColumn align="end">Hits</TableColumn>
                            <TableColumn class="whitespace-nowrap max-md:hidden">Last used</TableColumn>
                            <TableColumn class="w-12" />
                        </TableColumns>
                        <TableRows>
                            <TableRow v-for="row in redirects.data" :key="row.id">
                                <TableCell class="max-w-0">
                                    <div class="flex min-w-0 items-center gap-2">
                                        <Text variant="strong" class="truncate" :title="row.from">{{ row.from }}</Text>
                                        <Badge v-if="row.origin" size="sm" color="zinc" class="shrink-0">{{
                                            row.origin
                                        }}</Badge>
                                    </div>
                                    <RowDetails>
                                        <span class="min-w-0 truncate">→ {{ row.to }}</span>
                                    </RowDetails>
                                </TableCell>
                                <TableCell class="max-w-0 max-md:hidden">
                                    <Text class="truncate" :title="row.to">{{ row.to }}</Text>
                                </TableCell>
                                <TableCell class="max-md:hidden">
                                    <StatusBadge :color="row.status_code === 301 ? 'sky' : 'amber'">
                                        {{ row.status_code === 301 ? 'Permanent' : 'Temporary' }}
                                    </StatusBadge>
                                </TableCell>
                                <TableCell align="end" class="tabular-nums">{{
                                    row.hits.toLocaleString('en-US')
                                }}</TableCell>
                                <TableCell class="whitespace-nowrap max-md:hidden">{{ row.last_used }}</TableCell>
                                <TableCell align="end">
                                    <Dropdown v-if="can_edit" align="end">
                                        <template #trigger>
                                            <Button
                                                variant="ghost"
                                                size="sm"
                                                icon="ellipsis-horizontal"
                                                square
                                                :aria-label="`Actions for ${row.from}`"
                                            />
                                        </template>
                                        <Menu>
                                            <MenuItem
                                                icon="pencil"
                                                @select="openForm(row.id, row.from, row.to, row.status_code)"
                                                >Edit</MenuItem
                                            >
                                            <MenuSeparator />
                                            <MenuItem icon="trash" variant="danger" @select="confirmDelete(row)"
                                                >Delete</MenuItem
                                            >
                                        </Menu>
                                    </Dropdown>
                                </TableCell>
                            </TableRow>
                        </TableRows>
                    </Table>
                    <EmptyState
                        v-if="redirects.data.length === 0"
                        icon="arrow-uturn-right"
                        :heading="filters.q !== '' ? 'Nothing matches' : 'No redirects yet'"
                        :text="
                            filters.q !== ''
                                ? undefined
                                : 'Changing the web address of a published page adds one automatically.'
                        "
                        :filtered="filters.q !== ''"
                        @clear="search = ''"
                    >
                        <Button v-if="can_edit" variant="primary" icon="plus" @click="openForm(null, '', '', 301)"
                            >Add redirect</Button
                        >
                    </EmptyState>
                </div>
            </TabPanel>

            <TabPanel name="not-found">
                <div class="grid gap-6">
                    <Text>Addresses visitors asked for that do not exist, most requested first.</Text>

                    <Table :paginate="not_found">
                        <TableColumns>
                            <TableColumn class="w-full">Address</TableColumn>
                            <TableColumn align="end">Hits</TableColumn>
                            <TableColumn class="whitespace-nowrap max-md:hidden">Last seen</TableColumn>
                            <TableColumn class="w-12" />
                        </TableColumns>
                        <TableRows>
                            <TableRow v-for="row in not_found.data" :key="row.id">
                                <TableCell class="max-w-0">
                                    <Text variant="strong" class="truncate" :title="row.path">{{ row.path }}</Text>
                                    <Text v-if="row.referrer" size="sm" class="truncate" :title="row.referrer"
                                        >From {{ row.referrer }}</Text
                                    >
                                </TableCell>
                                <TableCell align="end" class="tabular-nums">{{
                                    row.hits.toLocaleString('en-US')
                                }}</TableCell>
                                <TableCell class="whitespace-nowrap max-md:hidden">{{ row.last_seen }}</TableCell>
                                <TableCell align="end">
                                    <Dropdown v-if="can_edit" align="end">
                                        <template #trigger>
                                            <Button
                                                variant="ghost"
                                                size="sm"
                                                icon="ellipsis-horizontal"
                                                square
                                                :aria-label="`Actions for ${row.path}`"
                                            />
                                        </template>
                                        <Menu>
                                            <MenuItem
                                                icon="arrow-uturn-right"
                                                @select="openForm(null, row.path, '', 301)"
                                                >Redirect</MenuItem
                                            >
                                            <MenuItem icon="x-mark" @select="dismiss(row)">Dismiss</MenuItem>
                                        </Menu>
                                    </Dropdown>
                                </TableCell>
                            </TableRow>
                        </TableRows>
                    </Table>
                    <EmptyState v-if="not_found.data.length === 0" icon="check-circle" heading="No broken links" />
                </div>
            </TabPanel>
        </TabGroup>

        <template v-if="can_edit">
            <Modal
                name="redirect-form"
                :heading="editingId === null ? 'Add a redirect' : 'Edit redirect'"
                class="md:w-[28rem]"
            >
                <form class="grid gap-6" @submit.prevent="save">
                    <Input
                        v-model="form.from"
                        label="Old address"
                        placeholder="/old-page"
                        :error="form.errors.from"
                        autofocus
                    />
                    <Input
                        v-model="form.to"
                        label="New address"
                        placeholder="/new-page"
                        description="A path on this site or a full web address. End both with /* to move a whole folder."
                        :error="form.errors.to"
                    />
                    <Select v-model="form.status_code" label="Type" :error="form.errors.status_code">
                        <SelectOption :value="301">Permanent (301)</SelectOption>
                        <SelectOption :value="302">Temporary (302)</SelectOption>
                    </Select>
                    <div class="flex">
                        <Spacer />
                        <Button type="submit" variant="primary" :loading="form.processing">Save</Button>
                    </div>
                </form>
            </Modal>

            <Modal name="import-redirects" heading="Import redirects" class="md:w-[28rem]">
                <Text class="mb-6"
                    >A CSV with the old address, the new address and optionally 301 or 302 on each line.</Text
                >
                <form class="grid gap-6" @submit.prevent="importCsv">
                    <div class="grid gap-2">
                        <input
                            ref="fileInput"
                            aria-label="CSV file"
                            :aria-invalid="upload.errors.csv ? 'true' : undefined"
                            :aria-describedby="upload.errors.csv ? 'redirects-csv-error' : undefined"
                            type="file"
                            accept=".csv,text/csv"
                            class="block w-full text-sm text-zinc-700 file:me-3 file:rounded-lg file:border-0 file:bg-zinc-800/5 file:px-3 file:py-2 file:text-sm pointer-coarse:file:py-2.5 file:font-medium file:text-zinc-800 hover:file:bg-zinc-800/10 dark:text-zinc-300 dark:file:bg-white/10 dark:file:text-white dark:hover:file:bg-white/20"
                            @change="chooseFile"
                        />
                        <FieldError id="redirects-csv-error" :message="upload.errors.csv" />
                    </div>
                    <div class="flex">
                        <Spacer />
                        <Button type="submit" variant="primary" :loading="upload.processing">Import</Button>
                    </div>
                </form>
            </Modal>

            <Modal name="delete-redirect" heading="Delete redirect">
                <Text>Visitors following the old address will see the not found page instead.</Text>
                <div class="mt-6 flex gap-3">
                    <Spacer />
                    <ModalClose>
                        <Button variant="ghost">Cancel</Button>
                    </ModalClose>
                    <Button variant="danger" @click="destroy">Delete</Button>
                </div>
            </Modal>
        </template>
    </AdminLayout>
</template>
