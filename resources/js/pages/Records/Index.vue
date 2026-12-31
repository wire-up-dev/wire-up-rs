<script setup lang="ts">
import FilterChip from '@/components/admin/FilterChip.vue';
import { Link as PageLink, router, useForm } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';
import BulkBar from '@/components/admin/BulkBar.vue';
import DeletedRecords, { type DeletedRow } from '@/components/admin/DeletedRecords.vue';
import EmptyState from '@/components/admin/EmptyState.vue';
import LanguageCodes, { type LocaleOption } from '@/components/admin/LanguageCodes.vue';
import PublishingDate, { type PublishingDay } from '@/components/admin/PublishingDate.vue';
import SortMenu from '@/components/admin/SortMenu.vue';
import StatusBadge from '@/components/admin/StatusBadge.vue';
import RowDetails from '@/components/admin/RowDetails.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { modal } from '@/lib/modals';
import { useSelection } from '@/lib/selection';
import { clearErrorsOnChange } from '@/lib/saving';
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

interface Status {
    value: string;
    label: string;
    color: string;
}

interface RecordRow {
    id: number;
    title: string;
    thumbnail: string | null;
    columns: string[];
    url: string | null;
    status: Status;
    publishing_date: PublishingDay | null;
    has_draft: boolean;
    published_locales: string[];
    updated_at: string;
}

interface Column {
    key: string;
    label: string;
    sortable: boolean;
}

interface FieldFilter {
    key: string;
    label: string;
    type: string;
    options: string[];
}

interface Filters {
    q: string;
    status: string;
    sort: string;
    direction: 'asc' | 'desc';
    f: Record<string, string>;
}

const props = defineProps<{
    record_type: { key: string; name: string; item_name: string; admin_only: boolean; has_image_field: boolean };
    records: Paginator<RecordRow>;
    columns: Column[];
    field_filters: FieldFilter[];
    filters: Filters;
    statuses: Status[];
    deleted: Paginator<DeletedRow> | null;
    has_deleted: boolean;
    locales: LocaleOption[];
    categories: { id: number; name: string }[];
    can: { create: boolean; edit: boolean; delete: boolean };
}>();

const filtered = computed(
    () =>
        props.filters.q !== '' ||
        props.filters.status !== '' ||
        Object.values(props.filters.f).some((value) => value !== ''),
);

const base = computed(() => `/admin/records/${props.record_type.key}`);

const search = ref(props.filters.q);
const status = ref(props.filters.status);
const fields = ref<Record<string, string>>({ ...props.filters.f });
const statusOptions = computed(() =>
    props.has_deleted || status.value === 'deleted'
        ? [...props.statuses, { value: 'deleted', label: 'Deleted' }]
        : props.statuses,
);
const statusLabel = computed(() => statusOptions.value.find((option) => option.value === status.value)?.label);
const hasFilters = computed(() => status.value !== '' || Object.values(fields.value).some((value) => value !== ''));

function params(changes: Partial<Filters> = {}): Record<string, unknown> {
    const byDefault = props.filters.sort === 'updated_at' && props.filters.direction === 'desc';
    const query: Record<string, unknown> = {
        ...props.filters,
        ...(byDefault ? { sort: '', direction: '' } : {}),
        q: search.value,
        status: status.value,
        f: Object.fromEntries(Object.entries(fields.value).filter(([, value]) => value !== '')),
        ...changes,
    };

    return Object.fromEntries(
        Object.entries(query).filter(
            ([, value]) => value !== '' && !(typeof value === 'object' && Object.keys(value as object).length === 0),
        ),
    );
}

function visit(changes: Partial<Filters> = {}): void {
    router.get(base.value, params(changes) as never, { preserveState: true, preserveScroll: true, replace: true });
}

let timer: ReturnType<typeof setTimeout> | undefined;
watch(search, () => {
    clearTimeout(timer);
    timer = setTimeout(() => visit(), 300);
});
watch(status, () => visit());
watch(fields, () => visit(), { deep: true });

function setField(key: string, value: string): void {
    fields.value = { ...fields.value, [key]: value };
}

function clearFilters(): void {
    status.value = '';
    fields.value = {};
}

function clearAll(): void {
    search.value = '';
    clearFilters();
}

function filterChip(filter: FieldFilter): string {
    const value = fields.value[filter.key] ?? '';
    const shown = filter.type === 'boolean' ? (value === '1' ? 'Yes' : 'No') : value;

    return `${filter.label}: ${shown}`;
}

function sortBy(column: string): void {
    const direction = props.filters.sort === column && props.filters.direction === 'asc' ? 'desc' : 'asc';
    visit({ sort: column, direction });
}

const sortOptions = computed(() => [
    { value: 'title', label: 'Title' },
    ...props.columns.filter((column) => column.sortable).map(({ key, label }) => ({ value: key, label })),
    { value: 'updated_at', label: 'Last updated' },
]);

const { selected, all, some, clear, toggleRow } = useSelection(() => props.records.data.map((row) => row.id));

function exportCsv(): void {
    const query = new URLSearchParams();
    const current = params();

    for (const [key, value] of Object.entries(current)) {
        if (key === 'f') {
            for (const [field, chosen] of Object.entries(value as Record<string, string>)) {
                query.append(`f[${field}]`, chosen);
            }
        } else {
            query.append(key, String(value));
        }
    }
    for (const id of selected.value) {
        query.append('ids[]', String(id));
    }

    window.location.href = `${base.value}/export?${query.toString()}`;
}

const creating = useForm({ title: '' });
clearErrorsOnChange(creating, () => creating.data());

function create(): void {
    creating.post(base.value);
}

const duplicating = useForm({ title: '' });
clearErrorsOnChange(duplicating, () => duplicating.data());
const duplicateId = ref<number | null>(null);

function duplicate(row: RecordRow): void {
    duplicateId.value = row.id;
    duplicating.clearErrors();
    duplicating.title = `Copy of ${row.title}`;
    modal('duplicate').show();
}

function confirmDuplicate(): void {
    duplicating.post(`${base.value}/${duplicateId.value}/duplicate`);
}

const deleting = ref<RecordRow | null>(null);

function confirmDelete(row: RecordRow): void {
    deleting.value = row;
    modal('confirm-delete').show();
}

function destroy(): void {
    if (!deleting.value) {
        return;
    }

    router.delete(`${base.value}/${deleting.value.id}`, {
        preserveScroll: true,
        onFinish: () => modal('confirm-delete').close(),
    });
}

function bulk(action: string): void {
    router.post(`${base.value}/bulk`, { action, ids: selected.value }, { preserveScroll: true, onSuccess: clear });
}

const categorizing = useForm<{ action: string; ids: number[]; category_id: number | null }>({
    action: 'category',
    ids: [],
    category_id: null,
});

function addToCategory(): void {
    categorizing.ids = selected.value;
    categorizing.post(`${base.value}/bulk`, {
        preserveScroll: true,
        onSuccess: () => {
            categorizing.reset();
            modal('bulk-category').close();
            clear();
        },
    });
}

function deleteSelected(): void {
    router.post(
        `${base.value}/bulk`,
        { action: 'delete', ids: selected.value },
        {
            preserveScroll: true,
            onSuccess: clear,
            onFinish: () => modal('bulk-delete').close(),
        },
    );
}

function titleOf(row: RecordRow): string {
    return row.title !== '' ? row.title : 'Untitled';
}

const WIDTHS = ['max-md:hidden lg:max-xl:hidden', 'max-xl:hidden', 'max-2xl:hidden'];

function columnFrom(index: number): string {
    return WIDTHS[index] ?? 'max-[110rem]:hidden';
}
</script>

<template>
    <AdminLayout :title="record_type.name">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem>{{ record_type.name }}</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <div class="grid gap-6">
            <div v-if="selected.length === 0" class="flex flex-wrap items-center gap-3">
                <ModalTrigger v-if="can.create" name="add-new">
                    <Button variant="primary" size="sm" icon="plus" icon-variant="outline" class="shrink-0">Add</Button>
                </ModalTrigger>

                <Dropdown v-if="statusOptions.length > 0 || field_filters.length > 0">
                    <template #trigger>
                        <Button size="sm" icon="funnel" icon-variant="outline" class="shrink-0">Filter</Button>
                    </template>
                    <Menu>
                        <MenuRadioGroup v-if="statusOptions.length > 0" v-model="status" heading="Status">
                            <MenuRadio value="">All</MenuRadio>
                            <MenuRadio v-for="option in statusOptions" :key="option.value" :value="option.value">{{
                                option.label
                            }}</MenuRadio>
                        </MenuRadioGroup>
                        <template v-for="(filter, index) in deleted ? [] : field_filters" :key="filter.key">
                            <MenuSeparator v-if="index > 0 || statusOptions.length > 0" />
                            <MenuRadioGroup
                                :model-value="fields[filter.key] ?? ''"
                                :heading="filter.label"
                                @update:model-value="setField(filter.key, String($event))"
                            >
                                <MenuRadio value="">All</MenuRadio>
                                <template v-if="filter.type === 'boolean'">
                                    <MenuRadio value="1">Yes</MenuRadio>
                                    <MenuRadio value="0">No</MenuRadio>
                                </template>
                                <template v-else>
                                    <MenuRadio v-for="option in filter.options" :key="option" :value="option">{{
                                        option
                                    }}</MenuRadio>
                                </template>
                            </MenuRadioGroup>
                        </template>
                        <template v-if="hasFilters">
                            <MenuSeparator />
                            <MenuItem icon="x-mark" @select="clearFilters">Clear filters</MenuItem>
                        </template>
                    </Menu>
                </Dropdown>
                <SortMenu
                    v-if="!deleted"
                    :options="sortOptions"
                    :sort="filters.sort"
                    :direction="filters.direction"
                    @sort="(sort, direction) => visit({ sort, direction })"
                />
                <FilterChip v-if="statusLabel" @click="status = ''">{{ statusLabel }}</FilterChip>
                <template v-for="filter in deleted ? [] : field_filters" :key="`chip-${filter.key}`">
                    <FilterChip v-if="(fields[filter.key] ?? '') !== ''" @click="setField(filter.key, '')">{{
                        filterChip(filter)
                    }}</FilterChip>
                </template>

                <div v-if="!deleted" class="ms-auto flex gap-3 max-sm:w-full">
                    <Input
                        v-model="search"
                        :aria-label="`Search ${record_type.name.toLowerCase()}`"
                        icon="magnifying-glass"
                        size="sm"
                        placeholder="Search..."
                        clearable
                        class="min-w-0 flex-1 sm:w-52 sm:flex-none"
                    />
                    <Button size="sm" icon="arrow-down-tray" icon-variant="outline" class="shrink-0" @click="exportCsv"
                        ><span class="max-sm:sr-only">Export</span></Button
                    >
                </div>
            </div>

            <BulkBar v-else :count="selected.length" @clear="clear">
                <template v-if="can.edit">
                    <template v-if="!record_type.admin_only">
                        <MenuItem icon="eye" @select="bulk('publish')">Publish</MenuItem>
                        <MenuItem icon="eye-slash" @select="bulk('unpublish')">Unpublish</MenuItem>
                    </template>
                    <MenuItem v-if="categories.length > 0" icon="tag" @select="modal('bulk-category').show()"
                        >Add to category</MenuItem
                    >
                </template>
                <MenuItem icon="arrow-down-tray" @select="exportCsv">Export</MenuItem>
                <template v-if="can.delete">
                    <MenuSeparator />
                    <MenuItem icon="trash" variant="danger" @select="modal('bulk-delete').show()">Delete</MenuItem>
                </template>
            </BulkBar>

            <DeletedRecords v-if="deleted" :items="deleted" :base="base" />
            <Table v-else :paginate="records" scroll>
                <TableColumns>
                    <TableColumn class="w-11 ps-3!">
                        <Checkbox v-model="all" :indeterminate="some" aria-label="Select all" />
                    </TableColumn>
                    <TableColumn
                        class="w-full md:min-w-56"
                        sortable
                        :sorted="filters.sort === 'title'"
                        :direction="filters.direction"
                        @sort="sortBy('title')"
                        >Title</TableColumn
                    >
                    <template v-for="(column, index) in columns" :key="column.key">
                        <TableColumn
                            v-if="column.sortable"
                            :class="columnFrom(index)"
                            sortable
                            :sorted="filters.sort === column.key"
                            :direction="filters.direction"
                            @sort="sortBy(column.key)"
                            >{{ column.label }}</TableColumn
                        >
                        <TableColumn v-else :class="columnFrom(index)">{{ column.label }}</TableColumn>
                    </template>
                    <TableColumn v-if="locales.length > 0" class="max-xl:hidden">Languages</TableColumn>
                    <TableColumn v-if="!record_type.admin_only" class="max-md:hidden">Status</TableColumn>
                    <TableColumn
                        class="whitespace-nowrap max-lg:hidden"
                        sortable
                        :sorted="filters.sort === 'updated_at'"
                        :direction="filters.direction"
                        @sort="sortBy('updated_at')"
                        >Last updated</TableColumn
                    >
                    <TableColumn class="w-12" pinned />
                </TableColumns>
                <TableRows>
                    <TableRow
                        v-for="row in records.data"
                        :key="row.id"
                        :tappable="selected.length === 0"
                        :selected="selected.includes(row.id)"
                        @dblclick="toggleRow($event, row.id)"
                        @mousedown="$event.detail > 1 && $event.preventDefault()"
                    >
                        <TableCell class="ps-3!">
                            <Checkbox v-model="selected" :value="row.id" :aria-label="`Select ${titleOf(row)}`" />
                        </TableCell>
                        <TableCell class="max-w-0">
                            <PageLink
                                :href="`${base}/${row.id}/edit`"
                                class="relative flex min-w-0 touch-target-y items-center gap-3"
                            >
                                <div
                                    v-if="record_type.has_image_field"
                                    class="size-9 shrink-0 overflow-hidden rounded-md border border-zinc-200 bg-zinc-100 dark:border-white/10 dark:bg-white/5"
                                >
                                    <img
                                        v-if="row.thumbnail"
                                        :src="row.thumbnail"
                                        alt=""
                                        class="size-full object-cover"
                                        loading="lazy"
                                    />
                                    <div
                                        v-else
                                        class="flex size-full items-center justify-center text-zinc-300 dark:text-zinc-600"
                                    >
                                        <Icon name="photo" class="size-4" />
                                    </div>
                                </div>
                                <Text variant="strong" class="truncate hover:underline" :title="titleOf(row)">{{
                                    titleOf(row)
                                }}</Text>
                            </PageLink>
                            <RowDetails>
                                <template v-if="!record_type.admin_only">
                                    <StatusBadge :color="row.status.color">{{ row.status.label }}</StatusBadge>
                                    <StatusBadge v-if="row.has_draft" color="amber">Unpublished changes</StatusBadge>
                                    <PublishingDate :date="row.publishing_date" />
                                </template>
                                <span>{{ row.updated_at }}</span>
                            </RowDetails>
                        </TableCell>
                        <TableCell
                            v-for="(value, index) in row.columns"
                            :key="index"
                            :class="`whitespace-nowrap ${columnFrom(index)}`"
                            >{{ value }}</TableCell
                        >
                        <TableCell v-if="locales.length > 0" class="whitespace-nowrap max-xl:hidden">
                            <LanguageCodes
                                :locales="locales"
                                :active="row.published_locales"
                                :live="row.status.color === 'green'"
                            />
                        </TableCell>
                        <TableCell v-if="!record_type.admin_only" class="max-md:hidden">
                            <div class="flex flex-wrap gap-1">
                                <StatusBadge :color="row.status.color">{{ row.status.label }}</StatusBadge>
                                <StatusBadge v-if="row.has_draft" color="amber">Unpublished changes</StatusBadge>
                            </div>
                            <PublishingDate :date="row.publishing_date" />
                        </TableCell>
                        <TableCell class="whitespace-nowrap max-lg:hidden">{{ row.updated_at }}</TableCell>
                        <TableCell align="end" pinned>
                            <Dropdown align="end">
                                <template #trigger>
                                    <Button
                                        variant="ghost"
                                        size="sm"
                                        icon="ellipsis-horizontal"
                                        square
                                        :aria-label="`Actions for ${titleOf(row)}`"
                                    />
                                </template>
                                <Menu>
                                    <MenuItem v-if="row.url" icon="eye" :href="row.url" external>View</MenuItem>
                                    <MenuItem v-if="can.create" icon="document-duplicate" @select="duplicate(row)"
                                        >Duplicate</MenuItem
                                    >
                                    <MenuItem v-if="can.edit" icon="pencil" :href="`${base}/${row.id}/edit`"
                                        >Edit</MenuItem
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
                v-if="!deleted && records.data.length === 0"
                icon="rectangle-stack"
                :heading="filtered ? 'Nothing matches' : `No ${record_type.name.toLowerCase()} yet`"
                :text="filtered ? undefined : 'Anything you add shows up here.'"
                :filtered="filtered"
                @clear="clearAll"
            >
                <Button v-if="can.create" variant="primary" icon="plus" @click="modal('add-new').show()">
                    Add {{ record_type.item_name }}
                </Button>
            </EmptyState>
        </div>

        <Modal name="add-new" :heading="`Add a new ${record_type.item_name}`" class="md:w-96">
            <form class="grid gap-6" @submit.prevent="create">
                <Input
                    v-model="creating.title"
                    label="Title"
                    badge="Required"
                    :error="creating.errors.title"
                    autofocus
                />
                <div class="flex">
                    <Spacer />
                    <Button type="submit" variant="primary" :loading="creating.processing">Create</Button>
                </div>
            </form>
        </Modal>

        <Modal name="duplicate" :heading="`Duplicate ${record_type.item_name}`" class="md:w-96">
            <form class="grid gap-6" @submit.prevent="confirmDuplicate">
                <Input v-model="duplicating.title" label="Title" :error="duplicating.errors.title" autofocus />
                <div class="flex gap-3">
                    <Spacer />
                    <ModalClose>
                        <Button variant="ghost">Cancel</Button>
                    </ModalClose>
                    <Button type="submit" variant="primary" icon="document-duplicate" :loading="duplicating.processing"
                        >Duplicate</Button
                    >
                </div>
            </form>
        </Modal>

        <Modal v-if="can.edit" name="bulk-category" heading="Add to category" class="md:w-96">
            <form class="grid gap-6" @submit.prevent="addToCategory">
                <Select
                    v-model="categorizing.category_id"
                    label="Category"
                    placeholder="Choose a category…"
                    searchable
                    :error="categorizing.errors.category_id"
                >
                    <SelectOption v-for="category in categories" :key="category.id" :value="category.id">{{
                        category.name
                    }}</SelectOption>
                </Select>
                <div class="flex gap-3">
                    <Spacer />
                    <ModalClose>
                        <Button variant="ghost">Cancel</Button>
                    </ModalClose>
                    <Button type="submit" variant="primary" :loading="categorizing.processing">Add</Button>
                </div>
            </form>
        </Modal>

        <Modal v-if="can.delete" name="bulk-delete" heading="Delete the selected items?">
            <Text>You can restore them for 30 days.</Text>
            <div class="mt-6 flex gap-3">
                <Spacer />
                <ModalClose>
                    <Button variant="ghost">Cancel</Button>
                </ModalClose>
                <Button variant="danger" @click="deleteSelected">Delete items</Button>
            </div>
        </Modal>

        <Modal name="confirm-delete" :heading="`Delete ${record_type.item_name}`">
            <Text>Delete “{{ deleting ? titleOf(deleting) : '' }}”? You can restore it for 30 days.</Text>
            <div class="mt-6 flex gap-3">
                <Spacer />
                <ModalClose>
                    <Button variant="ghost">Cancel</Button>
                </ModalClose>
                <Button variant="danger" @click="destroy">Delete {{ record_type.item_name }}</Button>
            </div>
        </Modal>
    </AdminLayout>
</template>
