<script setup lang="ts">
import FilterChip from '@/components/admin/FilterChip.vue';
import { Link as PageLink, router, useForm } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';
import BulkBar from '@/components/admin/BulkBar.vue';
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
    Badge,
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Checkbox,
    Dropdown,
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

interface PageRow {
    id: number;
    title: string;
    url: string;
    status: Status;
    publishing_date: PublishingDay | null;
    has_draft: boolean;
    published_locales: string[];
    updated_at: string;
    is_home: boolean;
    deletable: boolean;
}

interface Filters {
    q: string;
    status: string;
    sort: string;
    direction: 'asc' | 'desc';
}

const props = defineProps<{
    pages: Paginator<PageRow>;
    filters: Filters;
    statuses: Status[];
    locales: LocaleOption[];
    categories: { id: number; name: string }[];
    can: { create: boolean; edit: boolean; delete: boolean };
}>();

const filtered = computed(() => props.filters.q !== '' || props.filters.status !== '');

const search = ref(props.filters.q);
const status = ref(props.filters.status);
const statusLabel = computed(() => props.statuses.find((option) => option.value === status.value)?.label);
const bulkEnabled = computed(() => props.can.edit || props.can.delete);

function visit(changes: Partial<Filters>): void {
    const byDefault = props.filters.sort === 'updated_at' && props.filters.direction === 'desc';
    const query = {
        ...props.filters,
        ...(byDefault ? { sort: '', direction: '' } : {}),
        q: search.value,
        status: status.value,
        ...changes,
    };
    const params = Object.fromEntries(Object.entries(query).filter(([, value]) => value !== ''));

    router.get('/admin/pages', params, { preserveState: true, preserveScroll: true, replace: true });
}

let timer: ReturnType<typeof setTimeout> | undefined;
watch(search, () => {
    clearTimeout(timer);
    timer = setTimeout(() => visit({}), 300);
});
watch(status, () => visit({}));

function clearAll(): void {
    search.value = '';
    status.value = '';
}

function sortBy(column: string): void {
    const direction = props.filters.sort === column && props.filters.direction === 'asc' ? 'desc' : 'asc';
    visit({ sort: column, direction });
}

const sortOptions = computed(() => [
    { value: 'title', label: 'Title' },
    { value: 'updated_at', label: 'Last updated' },
]);

const { selected, all, some, clear, toggleRow } = useSelection(() => props.pages.data.map((row) => row.id));

const creating = useForm({ title: '' });
clearErrorsOnChange(creating, () => creating.data());

function create(): void {
    creating.post('/admin/pages');
}

const duplicating = useForm({ title: '' });
clearErrorsOnChange(duplicating, () => duplicating.data());
const duplicateId = ref<number | null>(null);

function duplicate(row: PageRow): void {
    duplicateId.value = row.id;
    duplicating.clearErrors();
    duplicating.title = `Copy of ${row.title}`;
    modal('duplicate').show();
}

function confirmDuplicate(): void {
    duplicating.post(`/admin/pages/${duplicateId.value}/duplicate`);
}

const deleting = ref<PageRow | null>(null);

function confirmDelete(row: PageRow): void {
    deleting.value = row;
    modal('confirm-delete').show();
}

function destroy(): void {
    if (!deleting.value) {
        return;
    }

    router.delete(`/admin/pages/${deleting.value.id}`, {
        preserveScroll: true,
        onFinish: () => modal('confirm-delete').close(),
    });
}

function bulk(action: string): void {
    router.post('/admin/pages/bulk', { action, ids: selected.value }, { preserveScroll: true, onSuccess: clear });
}

const categorizing = useForm<{ action: string; ids: number[]; category_id: number | null }>({
    action: 'category',
    ids: [],
    category_id: null,
});

function addToCategory(): void {
    categorizing.ids = selected.value;
    categorizing.post('/admin/pages/bulk', {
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
        '/admin/pages/bulk',
        { action: 'delete', ids: selected.value },
        {
            preserveScroll: true,
            onSuccess: clear,
            onFinish: () => modal('bulk-delete').close(),
        },
    );
}
</script>

<template>
    <AdminLayout title="Pages">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem>Pages</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <div class="grid gap-6">
            <div v-if="selected.length === 0" class="flex flex-wrap items-center gap-3">
                <ModalTrigger v-if="can.create" name="add-new">
                    <Button variant="primary" size="sm" icon="plus" icon-variant="outline" class="shrink-0">Add</Button>
                </ModalTrigger>

                <Dropdown>
                    <template #trigger>
                        <Button size="sm" icon="funnel" icon-variant="outline" class="shrink-0">Filter</Button>
                    </template>
                    <Menu>
                        <MenuRadioGroup v-model="status" heading="Status">
                            <MenuRadio value="">All</MenuRadio>
                            <MenuRadio v-for="option in statuses" :key="option.value" :value="option.value">{{
                                option.label
                            }}</MenuRadio>
                        </MenuRadioGroup>
                        <template v-if="status !== ''">
                            <MenuSeparator />
                            <MenuItem icon="x-mark" @select="status = ''">Clear filters</MenuItem>
                        </template>
                    </Menu>
                </Dropdown>
                <SortMenu
                    :options="sortOptions"
                    :sort="filters.sort"
                    :direction="filters.direction"
                    @sort="(sort, direction) => visit({ sort, direction })"
                />
                <FilterChip v-if="statusLabel" @click="status = ''">{{ statusLabel }}</FilterChip>

                <Input
                    v-model="search"
                    aria-label="Search pages"
                    icon="magnifying-glass"
                    size="sm"
                    placeholder="Search..."
                    clearable
                    class="ms-auto min-w-40 flex-1 sm:w-52 sm:flex-none"
                />
            </div>

            <BulkBar v-else-if="bulkEnabled" :count="selected.length" @clear="clear">
                <template v-if="can.edit">
                    <MenuItem icon="eye" @select="bulk('publish')">Publish</MenuItem>
                    <MenuItem icon="eye-slash" @select="bulk('unpublish')">Unpublish</MenuItem>
                    <MenuItem v-if="categories.length > 0" icon="tag" @select="modal('bulk-category').show()"
                        >Add to category</MenuItem
                    >
                </template>
                <template v-if="can.delete">
                    <MenuSeparator v-if="can.edit" />
                    <MenuItem icon="trash" variant="danger" @select="modal('bulk-delete').show()">Delete</MenuItem>
                </template>
            </BulkBar>

            <Table :paginate="pages" scroll>
                <TableColumns>
                    <TableColumn v-if="bulkEnabled" class="w-11 ps-3!">
                        <Checkbox v-model="all" :indeterminate="some" aria-label="Select all" />
                    </TableColumn>
                    <TableColumn
                        class="w-full md:min-w-42"
                        sortable
                        :sorted="filters.sort === 'title'"
                        :direction="filters.direction"
                        @sort="sortBy('title')"
                        >Title</TableColumn
                    >
                    <TableColumn v-if="locales.length > 0" class="max-md:hidden">Languages</TableColumn>
                    <TableColumn class="max-md:hidden">Status</TableColumn>
                    <TableColumn
                        class="whitespace-nowrap max-md:hidden"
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
                        v-for="row in pages.data"
                        :key="row.id"
                        :tappable="selected.length === 0"
                        :selected="selected.includes(row.id)"
                        @dblclick="bulkEnabled && toggleRow($event, row.id)"
                        @mousedown="$event.detail > 1 && $event.preventDefault()"
                    >
                        <TableCell v-if="bulkEnabled" class="ps-3!">
                            <Checkbox v-model="selected" :value="row.id" :aria-label="`Select ${row.title}`" />
                        </TableCell>
                        <TableCell class="max-w-0">
                            <div class="flex min-w-0 items-center justify-between gap-2">
                                <PageLink
                                    :href="`/admin/pages/${row.id}/edit`"
                                    class="relative flex min-w-0 touch-target-y items-center gap-2"
                                >
                                    <Text variant="strong" class="truncate hover:underline" :title="row.title">{{
                                        row.title
                                    }}</Text>
                                </PageLink>
                                <Badge v-if="row.is_home" size="sm" class="xl:mr-6">Homepage</Badge>
                            </div>
                            <RowDetails>
                                <StatusBadge :color="row.status.color">{{ row.status.label }}</StatusBadge>
                                <StatusBadge v-if="row.has_draft" color="amber">Unpublished changes</StatusBadge>
                                <PublishingDate :date="row.publishing_date" />
                                <span>{{ row.updated_at }}</span>
                            </RowDetails>
                        </TableCell>
                        <TableCell v-if="locales.length > 0" class="whitespace-nowrap max-md:hidden">
                            <LanguageCodes
                                :locales="locales"
                                :active="row.published_locales"
                                :live="row.status.color === 'green'"
                            />
                        </TableCell>
                        <TableCell class="max-md:hidden">
                            <div class="flex flex-wrap gap-1">
                                <StatusBadge :color="row.status.color">{{ row.status.label }}</StatusBadge>
                                <StatusBadge v-if="row.has_draft" color="amber">Unpublished changes</StatusBadge>
                            </div>
                            <PublishingDate :date="row.publishing_date" />
                        </TableCell>
                        <TableCell class="whitespace-nowrap max-md:hidden">{{ row.updated_at }}</TableCell>
                        <TableCell align="end" pinned>
                            <Dropdown align="end">
                                <template #trigger>
                                    <Button
                                        variant="ghost"
                                        size="sm"
                                        icon="ellipsis-horizontal"
                                        square
                                        :aria-label="`Actions for ${row.title}`"
                                    />
                                </template>
                                <Menu>
                                    <MenuItem icon="eye" :href="row.url" external>View</MenuItem>
                                    <MenuItem v-if="can.create" icon="document-duplicate" @select="duplicate(row)"
                                        >Duplicate</MenuItem
                                    >
                                    <MenuItem v-if="can.edit" icon="pencil" :href="`/admin/pages/${row.id}/edit`"
                                        >Edit</MenuItem
                                    >
                                    <template v-if="row.deletable && can.delete">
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
                v-if="pages.data.length === 0"
                icon="document-text"
                :heading="filtered ? 'Nothing matches' : 'No pages yet'"
                :text="filtered ? undefined : 'Pages you add show up here.'"
                :filtered="filtered"
                @clear="clearAll"
            >
                <Button v-if="can.create" variant="primary" icon="plus" @click="modal('add-new').show()">
                    Add page
                </Button>
            </EmptyState>
        </div>

        <Modal name="add-new" heading="Add a new page" class="md:w-96">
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

        <Modal name="duplicate" heading="Duplicate page" class="md:w-96">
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

        <Modal v-if="can.delete" name="bulk-delete" heading="Delete the selected pages?">
            <Text>This can’t be undone.</Text>
            <div class="mt-6 flex gap-3">
                <Spacer />
                <ModalClose>
                    <Button variant="ghost">Cancel</Button>
                </ModalClose>
                <Button variant="danger" @click="deleteSelected">Delete pages</Button>
            </div>
        </Modal>

        <Modal name="confirm-delete" heading="Delete page">
            <Text>Delete “{{ deleting?.title }}”? This can’t be undone.</Text>
            <div class="mt-6 flex gap-3">
                <Spacer />
                <ModalClose>
                    <Button variant="ghost">Cancel</Button>
                </ModalClose>
                <Button variant="danger" @click="destroy">Delete page</Button>
            </div>
        </Modal>
    </AdminLayout>
</template>
