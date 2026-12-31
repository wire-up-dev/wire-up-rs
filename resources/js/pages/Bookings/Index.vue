<script setup lang="ts">
import FilterChip from '@/components/admin/FilterChip.vue';
import { Link as PageLink, router, useForm } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';
import CancelBooking from '@/components/admin/CancelBooking.vue';
import EmptyState from '@/components/admin/EmptyState.vue';
import StatusBadge from '@/components/admin/StatusBadge.vue';
import RowDetails from '@/components/admin/RowDetails.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { modal } from '@/lib/modals';
import { useSending } from '@/lib/sending';
import { useTakenTimes } from '@/lib/taken-times';
import { clearErrorsOnChange } from '@/lib/saving';
import {
    Badge,
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Callout,
    DatePicker,
    Dropdown,
    Input,
    Link,
    Menu,
    MenuItem,
    MenuRadio,
    MenuRadioGroup,
    MenuSeparator,
    Modal,
    ModalClose,
    Radio,
    RadioGroup,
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
    Textarea,
    TimePicker,
} from '@/components/ui';
import type { Paginator } from '@/components/ui/pagination';

interface BookingRow {
    id: number;
    when: string;
    name: string | null;
    blocked: boolean;
    email: string | null;
    service: string;
    status: { value: string; label: string; color: string };
    clashed: boolean;
    refundable: boolean;
    confirmed: boolean;
    upcoming: boolean;
    can_delete: boolean;
}

interface Filters {
    q: string;
    status: string;
    when: 'upcoming' | 'past';
}

const props = defineProps<{
    bookings: Paginator<BookingRow>;
    filters: Filters;
    statuses: { value: string; label: string }[];
    services: { id: number; title: string }[];
    timezone: string;
    opens: Record<string, string>;
    availability_set: boolean;
    emails_customers: boolean;
    can: { edit: boolean; delete: boolean; settings: boolean };
}>();

const base = '/admin/bookings';
const filtered = computed(() => props.filters.q !== '' || props.filters.status !== '');

const search = ref(props.filters.q);
const status = ref(props.filters.status);
const when = ref(props.filters.when);

function clearAll(): void {
    search.value = '';
    status.value = '';
}

function visit(): void {
    const query: Record<string, string> = { q: search.value, status: status.value };
    if (when.value === 'past') {
        query.when = 'past';
    }

    router.get(base, Object.fromEntries(Object.entries(query).filter(([, value]) => value !== '')), {
        preserveState: true,
        preserveScroll: true,
        replace: true,
    });
}

let timer: ReturnType<typeof setTimeout> | undefined;
watch(search, () => {
    clearTimeout(timer);
    timer = setTimeout(visit, 300);
});
watch([status, when], visit);

function statusLabel(value: string): string {
    return props.statuses.find((option) => option.value === value)?.label ?? value;
}

const who = (row: BookingRow): string => row.name ?? (row.blocked ? 'Blocked time' : 'No name');

const BLOCKED = 'blocked';

const blank = {
    service: '' as string | number,
    day: '' as string | null,
    time: '',
    duration: 60,
    name: '',
    email: '',
    phone: '',
    notes: '',
};

const adding = useForm({ ...blank });
clearErrorsOnChange(adding, () => adding.data());

const { times: taken, clash } = useTakenTimes(() => ({
    day: adding.day,
    time: adding.time,
    service: adding.service,
    minutes: adding.service === BLOCKED ? adding.duration : undefined,
}));

const opensAt = computed(() => {
    const [year, month, day] = (adding.day ?? '').split('-').map(Number);
    const weekday = day ? new Date(year, month - 1, day).getDay() || 7 : 0;

    return props.opens[weekday] ?? Object.values(props.opens).sort()[0];
});

const past = computed(() => {
    const [today = '', now = ''] = new Intl.DateTimeFormat('sv-SE', {
        timeZone: props.timezone,
        dateStyle: 'short',
        timeStyle: 'short',
    })
        .format(new Date())
        .split(' ');

    if (adding.day && adding.day < today) {
        return 'This day has passed.';
    }

    return adding.day === today && adding.time && adding.time < now ? 'This time has passed.' : null;
});

function openAdd(): void {
    adding.defaults({ ...blank });
    adding.reset();
    adding.service = props.services.length === 0 ? BLOCKED : '';
    adding.clearErrors();
    modal('add-booking').show();
}

function add(): void {
    adding
        .transform((data) =>
            data.service === BLOCKED ? { ...data, name: '', email: '', phone: '' } : { ...data, duration: null },
        )
        .post(base, {
            preserveScroll: true,
            onSuccess: () => modal('add-booking').close(),
        });
}

const chosen = ref<BookingRow | null>(null);
const { sending, during } = useSending<'cancel' | 'delete'>();

function confirm(name: 'cancel-booking' | 'delete-booking', row: BookingRow): void {
    chosen.value = row;
    modal(name).show();
}

function cancel(): void {
    router.post(
        `${base}/${chosen.value?.id}/cancel`,
        {},
        during('cancel', { onFinish: () => modal('cancel-booking').close() }),
    );
}

function destroy(): void {
    router.delete(`${base}/${chosen.value?.id}`, during('delete', { onFinish: () => modal('delete-booking').close() }));
}
</script>

<template>
    <AdminLayout title="Bookings">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem>Bookings</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <div class="grid gap-6">
            <Callout v-if="!availability_set" icon="clock" variant="warning" data-availability-missing>
                Visitors can book once you set your hours and time zone.
                <Link v-if="can.settings" href="/admin/settings/bookings">Set availability</Link>
            </Callout>

            <div class="flex flex-wrap items-center gap-3">
                <Button
                    v-if="can.edit"
                    variant="primary"
                    size="sm"
                    icon="plus"
                    icon-variant="outline"
                    class="shrink-0"
                    data-add-new
                    @click="openAdd"
                    >Add</Button
                >
                <RadioGroup v-model="when" variant="segmented" size="sm" aria-label="When" class="shrink-0">
                    <Radio value="upcoming" label="Upcoming" />
                    <Radio value="past" label="Past" />
                </RadioGroup>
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
                <FilterChip v-if="status !== ''" @click="status = ''">{{ statusLabel(status) }}</FilterChip>

                <Input
                    v-model="search"
                    aria-label="Search bookings"
                    icon="magnifying-glass"
                    size="sm"
                    placeholder="Search..."
                    clearable
                    class="ms-auto min-w-40 flex-1 sm:w-52 sm:flex-none"
                />
                <Button
                    v-if="can.settings"
                    size="sm"
                    icon="clock"
                    icon-variant="outline"
                    class="shrink-0"
                    href="/admin/settings/bookings"
                    >Availability</Button
                >
            </div>

            <Table :paginate="bookings">
                <TableColumns>
                    <TableColumn class="max-md:w-full">When</TableColumn>
                    <TableColumn class="w-1/2 max-md:hidden">Who</TableColumn>
                    <TableColumn class="w-1/2 max-md:hidden">Service</TableColumn>
                    <TableColumn class="max-md:hidden">Status</TableColumn>
                    <TableColumn class="w-12" />
                </TableColumns>
                <TableRows>
                    <TableRow v-for="row in bookings.data" :key="row.id" tappable :data-booking="row.id">
                        <TableCell class="max-md:max-w-0 md:whitespace-nowrap">
                            <PageLink
                                :href="`${base}/${row.id}`"
                                class="relative inline-block touch-target-y font-medium hover:underline"
                                >{{ row.when }}</PageLink
                            >
                            <RowDetails>
                                <StatusBadge :color="row.status.color">{{ row.status.label }}</StatusBadge>
                                <Badge v-if="row.clashed" size="sm" color="red" icon="exclamation-triangle"
                                    >Clash</Badge
                                >
                                <span class="min-w-0 truncate">{{
                                    [who(row), row.service].filter(Boolean).join(' · ')
                                }}</span>
                            </RowDetails>
                        </TableCell>
                        <TableCell class="max-w-0 max-md:hidden">
                            <div class="min-w-0">
                                <Text variant="strong" class="truncate" :title="row.name ?? undefined">{{
                                    who(row)
                                }}</Text>
                                <Text v-if="row.email" class="truncate" :title="row.email">{{ row.email }}</Text>
                            </div>
                        </TableCell>
                        <TableCell class="max-w-0 truncate max-md:hidden" :title="row.service">{{
                            row.service
                        }}</TableCell>
                        <TableCell class="max-md:hidden">
                            <div class="flex items-center gap-2">
                                <StatusBadge :color="row.status.color">{{ row.status.label }}</StatusBadge>
                                <Badge v-if="row.clashed" size="sm" color="red" icon="exclamation-triangle"
                                    >Clash</Badge
                                >
                            </div>
                        </TableCell>
                        <TableCell align="end">
                            <Dropdown align="end">
                                <template #trigger>
                                    <Button
                                        variant="ghost"
                                        size="sm"
                                        icon="ellipsis-horizontal"
                                        square
                                        :aria-label="`Actions for ${row.name ?? row.when}`"
                                    />
                                </template>
                                <Menu>
                                    <MenuItem icon="eye" :href="`${base}/${row.id}`">View</MenuItem>
                                    <template v-if="can.edit && row.confirmed">
                                        <MenuItem icon="arrows-right-left" :href="`${base}/${row.id}?move=1`"
                                            >Move…</MenuItem
                                        >
                                        <template v-if="row.upcoming">
                                            <MenuSeparator />
                                            <MenuItem
                                                icon="x-circle"
                                                variant="danger"
                                                @select="confirm('cancel-booking', row)"
                                                >Cancel</MenuItem
                                            >
                                        </template>
                                    </template>
                                    <template v-if="can.delete && row.can_delete">
                                        <MenuSeparator />
                                        <MenuItem icon="trash" variant="danger" @select="confirm('delete-booking', row)"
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
                v-if="bookings.data.length === 0"
                icon="calendar-days"
                :heading="
                    filtered ? 'Nothing matches' : filters.when === 'past' ? 'No past bookings' : 'No upcoming bookings'
                "
                :text="filtered ? undefined : 'Bookings made on the site show up here.'"
                help="shop"
                :filtered="filtered"
                @clear="clearAll"
            />
        </div>

        <CancelBooking
            v-if="can.edit"
            :name="chosen?.name"
            :email="chosen?.email"
            :emails="emails_customers"
            :refundable="chosen?.refundable ?? false"
            :sending="sending === 'cancel'"
            @confirm="cancel"
        />

        <Modal v-if="can.delete" name="delete-booking" heading="Delete booking">
            <Text>Delete this booking? This cannot be undone.</Text>
            <div class="mt-6 flex gap-3">
                <Spacer />
                <ModalClose>
                    <Button variant="ghost">Cancel</Button>
                </ModalClose>
                <Button variant="danger" :loading="sending === 'delete'" @click="destroy">Delete</Button>
            </div>
        </Modal>

        <Modal v-if="can.edit" name="add-booking" heading="Add booking" class="w-full md:max-w-lg">
            <form class="space-y-6" data-add-booking novalidate @submit.prevent="add">
                <Select
                    v-model="adding.service"
                    label="Service"
                    badge="Required"
                    placeholder="Select a service"
                    :error="adding.errors.service"
                >
                    <SelectOption v-for="service in services" :key="service.id" :value="service.id">{{
                        service.title
                    }}</SelectOption>
                    <SelectOption :value="BLOCKED">Block time without a customer</SelectOption>
                </Select>

                <div class="grid items-start gap-4 sm:grid-cols-2">
                    <DatePicker v-model="adding.day" label="Day" badge="Required" :error="adding.errors.day" />
                    <TimePicker
                        v-model="adding.time"
                        :interval="15"
                        :start="opensAt"
                        :taken="taken"
                        label="Time"
                        badge="Required"
                        :error="clash ?? adding.errors.time"
                    />
                </div>

                <div role="status" class="empty:hidden" data-past-booking>
                    <Callout v-if="past" icon="clock" variant="warning"
                        >{{ past }} The booking will be listed under Past.</Callout
                    >
                </div>

                <Input
                    v-if="adding.service === BLOCKED"
                    v-model="adding.duration"
                    type="number"
                    step="5"
                    min="5"
                    label="Length in minutes"
                    badge="Required"
                    :error="adding.errors.duration"
                />

                <Text
                    >Times are in {{ timezone.replaceAll('_', ' ') }}. Your weekly hours don’t apply here, but the time
                    must be free.</Text
                >

                <div v-if="adding.service !== BLOCKED" class="grid gap-4 sm:grid-cols-2">
                    <Input v-model="adding.name" label="Name" :error="adding.errors.name" />
                    <Input
                        v-model="adding.email"
                        type="email"
                        label="Email"
                        :description="emails_customers ? 'They get a confirmation email.' : undefined"
                        :error="adding.errors.email"
                    />
                </div>
                <Input
                    v-if="adding.service !== BLOCKED"
                    v-model="adding.phone"
                    label="Phone"
                    :error="adding.errors.phone"
                />
                <Textarea v-model="adding.notes" :rows="3" label="Notes" :error="adding.errors.notes" />

                <div class="flex justify-end gap-2">
                    <ModalClose>
                        <Button variant="ghost">Cancel</Button>
                    </ModalClose>
                    <Button type="submit" variant="primary" :loading="adding.processing">{{
                        adding.service === BLOCKED ? 'Block time' : 'Add booking'
                    }}</Button>
                </div>
            </form>
        </Modal>
    </AdminLayout>
</template>
