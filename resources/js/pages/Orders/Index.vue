<script setup lang="ts">
import FilterChip from '@/components/admin/FilterChip.vue';
import { Link as PageLink, router } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';
import BulkBar from '@/components/admin/BulkBar.vue';
import EmptyState from '@/components/admin/EmptyState.vue';
import StatusBadge from '@/components/admin/StatusBadge.vue';
import CancelOrder from '@/components/admin/CancelOrder.vue';
import RowDetails from '@/components/admin/RowDetails.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { modal } from '@/lib/modals';
import { useSending } from '@/lib/sending';
import { useSelection } from '@/lib/selection';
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
    Table,
    TableCell,
    TableColumn,
    TableColumns,
    TableRow,
    TableRows,
    Text,
} from '@/components/ui';
import type { Paginator } from '@/components/ui/pagination';

interface OrderRow {
    id: number;
    reference: string;
    name: string | null;
    email: string | null;
    status: { value: string; label: string; color: string };
    oversold: boolean;
    total: string;
    placed: string;
    can_fulfil: boolean;
    fulfilled: boolean;
    can_refund: boolean;
    pending: boolean;
}

interface Filters {
    q: string;
    status: string;
    sort: string;
    direction: 'asc' | 'desc';
}

const props = defineProps<{
    orders: Paginator<OrderRow>;
    filters: Filters;
    statuses: { value: string; label: string }[];
    can: { edit: boolean };
}>();

const base = '/admin/orders';
const filtered = computed(() => props.filters.q !== '' || props.filters.status !== '');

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
    const direction = props.filters.sort === column && props.filters.direction === 'desc' ? 'asc' : 'desc';
    visit({ sort: column, direction });
}

function statusLabel(value: string): string {
    return props.statuses.find((option) => option.value === value)?.label ?? value;
}

function exportCsv(): void {
    window.location.href = `${base}/export?${new URLSearchParams(params()).toString()}`;
}

const { selected, all, some, clear, toggleRow } = useSelection(() => props.orders.data.map((row) => row.id));

function bulk(action: 'fulfil' | 'unfulfil'): void {
    router.post(`${base}/bulk`, { action, ids: selected.value }, { preserveScroll: true, onSuccess: clear });
}

function toggleSelected(event: MouseEvent, id: number): void {
    if (props.can.edit) {
        toggleRow(event, id);
    }
}

function fulfil(row: OrderRow): void {
    router.post(`${base}/${row.id}/fulfil`, {}, { preserveScroll: true });
}

function unfulfil(row: OrderRow): void {
    router.post(`${base}/${row.id}/unfulfil`, {}, { preserveScroll: true });
}

const cancelling = ref<OrderRow | null>(null);
const { sending, during } = useSending<'cancel'>();

function confirmCancel(row: OrderRow): void {
    cancelling.value = row;
    modal('cancel-order').show();
}

function cancel(): void {
    if (!cancelling.value) {
        return;
    }

    router.post(
        `${base}/${cancelling.value.id}/cancel`,
        {},
        during('cancel', { onFinish: () => modal('cancel-order').close() }),
    );
}
</script>

<template>
    <AdminLayout title="Orders">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem>Orders</BreadcrumbsItem>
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
                <FilterChip v-if="status !== ''" aria-label="Remove filter" @click="status = ''">{{
                    statusLabel(status)
                }}</FilterChip>

                <Input
                    v-model="search"
                    aria-label="Search orders"
                    icon="magnifying-glass"
                    size="sm"
                    placeholder="Search..."
                    clearable
                    class="ms-auto min-w-28 flex-1 sm:w-52 sm:flex-none"
                />
                <Button size="sm" icon="arrow-down-tray" icon-variant="outline" class="shrink-0" @click="exportCsv"
                    >Export</Button
                >
            </div>

            <BulkBar v-else :count="selected.length" @clear="clear">
                <MenuItem icon="truck" @select="bulk('fulfil')">Mark as fulfilled</MenuItem>
                <MenuItem icon="arrow-uturn-left" @select="bulk('unfulfil')">Mark as not fulfilled</MenuItem>
            </BulkBar>

            <Table :paginate="orders" scroll>
                <TableColumns>
                    <TableColumn v-if="can.edit" class="w-11 ps-3!">
                        <Checkbox v-model="all" :indeterminate="some" aria-label="Select all" />
                    </TableColumn>
                    <TableColumn
                        class="whitespace-nowrap max-md:w-full"
                        sortable
                        :sorted="filters.sort === 'reference'"
                        :direction="filters.direction"
                        @sort="sortBy('reference')"
                        >Order</TableColumn
                    >
                    <TableColumn class="w-full max-md:hidden">Customer</TableColumn>
                    <TableColumn class="max-md:hidden">Status</TableColumn>
                    <TableColumn
                        class="whitespace-nowrap"
                        align="end"
                        sortable
                        :sorted="filters.sort === 'total_amount'"
                        :direction="filters.direction"
                        @sort="sortBy('total_amount')"
                        >Total</TableColumn
                    >
                    <TableColumn
                        class="whitespace-nowrap max-xl:min-w-30 max-md:hidden"
                        sortable
                        :sorted="filters.sort === 'created_at'"
                        :direction="filters.direction"
                        @sort="sortBy('created_at')"
                        >Placed on</TableColumn
                    >
                    <TableColumn class="w-12" pinned />
                </TableColumns>
                <TableRows>
                    <TableRow
                        v-for="row in orders.data"
                        :key="row.id"
                        :tappable="selected.length === 0"
                        :selected="selected.includes(row.id)"
                        data-order-row
                        @dblclick="toggleSelected($event, row.id)"
                        @mousedown="$event.detail > 1 && $event.preventDefault()"
                    >
                        <TableCell v-if="can.edit" class="ps-3! align-top md:align-middle">
                            <Checkbox
                                v-model="selected"
                                :value="row.id"
                                :aria-label="`Select order ${row.reference}`"
                            />
                        </TableCell>
                        <TableCell class="align-top whitespace-nowrap max-md:max-w-0 md:align-middle">
                            <PageLink
                                :href="`${base}/${row.id}`"
                                class="relative inline-block touch-target-y font-medium hover:underline"
                                >{{ row.reference }}</PageLink
                            >
                            <Text
                                variant="strong"
                                class="truncate md:hidden"
                                :title="row.name ?? row.email ?? undefined"
                                >{{ row.name ?? row.email ?? 'Guest' }}</Text
                            >
                            <RowDetails class="whitespace-normal">
                                <StatusBadge :color="row.status.color" class="whitespace-normal">{{
                                    row.status.label
                                }}</StatusBadge>
                                <Badge v-if="row.oversold" size="sm" color="red" icon="exclamation-triangle"
                                    >Oversold</Badge
                                >
                                <span>{{ row.placed }}</span>
                            </RowDetails>
                        </TableCell>
                        <TableCell class="max-w-0 max-md:hidden">
                            <div class="min-w-0">
                                <Text variant="strong" class="truncate" :title="row.name ?? undefined">{{
                                    row.name ?? 'Guest'
                                }}</Text>
                                <Text v-if="row.email" class="truncate" :title="row.email">{{ row.email }}</Text>
                            </div>
                        </TableCell>
                        <TableCell class="max-md:hidden">
                            <div class="flex items-center gap-2">
                                <StatusBadge :color="row.status.color">{{ row.status.label }}</StatusBadge>
                                <Badge v-if="row.oversold" size="sm" color="red" icon="exclamation-triangle"
                                    >Oversold</Badge
                                >
                            </div>
                        </TableCell>
                        <TableCell align="end" class="align-top whitespace-nowrap tabular-nums md:align-middle">{{
                            row.total
                        }}</TableCell>
                        <TableCell class="max-md:hidden xl:whitespace-nowrap">{{ row.placed }}</TableCell>
                        <TableCell align="end" pinned>
                            <Dropdown align="end">
                                <template #trigger>
                                    <Button
                                        variant="ghost"
                                        size="sm"
                                        icon="ellipsis-horizontal"
                                        square
                                        :aria-label="`Actions for order ${row.reference}`"
                                    />
                                </template>
                                <Menu>
                                    <MenuItem icon="eye" :href="`${base}/${row.id}`">View</MenuItem>
                                    <template v-if="can.edit">
                                        <MenuItem v-if="row.can_fulfil" icon="truck" @select="fulfil(row)"
                                            >Mark as fulfilled</MenuItem
                                        >
                                        <MenuItem v-if="row.fulfilled" icon="arrow-uturn-left" @select="unfulfil(row)"
                                            >Mark as not fulfilled</MenuItem
                                        >
                                        <MenuItem
                                            v-if="row.can_refund"
                                            icon="receipt-refund"
                                            :href="`${base}/${row.id}?refund=1`"
                                            >Refund…</MenuItem
                                        >
                                        <template v-if="row.pending">
                                            <MenuSeparator />
                                            <MenuItem icon="x-circle" variant="danger" @select="confirmCancel(row)"
                                                >Cancel order</MenuItem
                                            >
                                        </template>
                                    </template>
                                </Menu>
                            </Dropdown>
                        </TableCell>
                    </TableRow>
                </TableRows>
            </Table>
            <EmptyState
                v-if="orders.data.length === 0"
                icon="shopping-bag"
                :heading="filtered ? 'Nothing matches' : 'No orders yet'"
                :text="filtered ? undefined : 'Orders from the shop show up here.'"
                help="shop"
                :filtered="filtered"
                @clear="clearAll"
            />
        </div>

        <CancelOrder
            v-if="can.edit"
            :reference="cancelling?.reference ?? ''"
            :sending="sending !== null"
            @confirm="cancel"
        />
    </AdminLayout>
</template>
