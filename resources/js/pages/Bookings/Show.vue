<script setup lang="ts">
import { listUrl } from '@/lib/lists';
import { Link as PageLink, router, useForm } from '@inertiajs/vue3';
import { computed, onMounted, ref } from 'vue';
import BreadcrumbsMenu from '@/components/admin/BreadcrumbsMenu.vue';
import CancelBooking from '@/components/admin/CancelBooking.vue';
import StatusBadge from '@/components/admin/StatusBadge.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { emailLink, phoneLink, noEmailReason } from '@/lib/contact';
import { modal } from '@/lib/modals';
import { useSending } from '@/lib/sending';
import { useTakenTimes } from '@/lib/taken-times';
import { relativeTime } from '@/lib/time';
import {
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Callout,
    Card,
    DatePicker,
    Description,
    Heading,
    Input,
    Link,
    Modal,
    ModalClose,
    ModalTrigger,
    Separator,
    Spacer,
    Text,
    TimePicker,
} from '@/components/ui';

interface Booking {
    id: number;
    reference: string;
    service: string;
    status: { value: string; label: string; color: string };
    clashed: boolean;
    when: string;
    length: string;
    timezone: string;
    their_time: string | null;
    name: string | null;
    blocked: boolean;
    email: string | null;
    phone: string | null;
    notes: string | null;
    by_staff: boolean;
    locale: string | null;
    cancelled_at: string | null;
    created_at: string;
    confirmed: boolean;
    upcoming: boolean;
    can_delete: boolean;
    order: { reference: string; url: string | null; refundable: boolean } | null;
}

const props = defineProps<{
    booking: Booking;
    move_to: { day: string; time: string };
    open_move: boolean;
    emails_customers: boolean;
    can: { edit: boolean; delete: boolean };
}>();

const base = `/admin/bookings/${props.booking.id}`;
const canMove = computed(() => props.booking.confirmed && props.can.edit);
const canCancel = computed(() => props.booking.confirmed && props.booking.upcoming);

const moving = useForm({ day: props.move_to.day as string | null, time: props.move_to.time });

const movable = ref(false);

const { times: taken, clash } = useTakenTimes(() => ({
    day: movable.value ? moving.day : null,
    time: moving.time,
    booking: props.booking.id,
}));

function openMove(): void {
    moving.day = props.move_to.day;
    moving.time = props.move_to.time;
    moving.clearErrors();
    movable.value = true;
    modal('reschedule-booking').show();
}

function move(): void {
    moving.post(`${base}/move`, {
        preserveScroll: true,
        onSuccess: () => modal('reschedule-booking').close(),
    });
}

const { sending, during } = useSending<'cancel' | 'delete'>();

function cancel(): void {
    router.post(`${base}/cancel`, {}, during('cancel', { onFinish: () => modal('cancel-booking').close() }));
}

function destroy(): void {
    router.delete(`${base}?from=show`, during('delete', { onFinish: () => modal('delete-booking').close() }));
}

onMounted(() => {
    if (props.open_move) {
        openMove();
    }
});
</script>

<template>
    <AdminLayout :title="`Booking ${booking.reference}`">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem :href="listUrl('/admin/bookings')">Bookings</BreadcrumbsItem>
                <BreadcrumbsItem>{{ booking.name ?? booking.reference }}</BreadcrumbsItem>
            </Breadcrumbs>
            <BreadcrumbsMenu
                :title="booking.name ?? booking.reference"
                :parent="{ label: 'Bookings', href: '/admin/bookings' }"
            />
        </template>

        <div class="grid items-stretch gap-10 md:grid-cols-5">
            <div class="grid max-w-5xl content-start gap-6 md:col-span-3">
                <section class="grid gap-2 pb-6">
                    <div class="flex items-center justify-between gap-3">
                        <Heading :level="2">{{ booking.service }}</Heading>
                        <StatusBadge :color="booking.status.color">{{ booking.status.label }}</StatusBadge>
                    </div>
                    <Description>{{ booking.when }}</Description>

                    <Callout
                        v-if="booking.clashed"
                        icon="exclamation-triangle"
                        variant="danger"
                        class="mt-4"
                        heading="This booking clashes with another one"
                        text="The payment arrived after the checkout had expired and someone else had booked the time. Agree on a new time with them, or refund the order."
                    />

                    <dl class="mt-6 grid gap-x-6 gap-y-4 sm:grid-cols-[8rem_1fr]">
                        <dt class="text-sm font-medium text-zinc-500 dark:text-zinc-300">Length</dt>
                        <dd>{{ booking.length }}</dd>
                        <dt class="text-sm font-medium text-zinc-500 dark:text-zinc-300">Time zone</dt>
                        <dd>{{ booking.timezone }}</dd>
                        <template v-if="booking.their_time">
                            <dt class="text-sm font-medium text-zinc-500 dark:text-zinc-300">Their time</dt>
                            <dd>{{ booking.their_time }}</dd>
                        </template>
                        <dt class="text-sm font-medium text-zinc-500 dark:text-zinc-300">Name</dt>
                        <dd class="break-words">
                            {{ booking.name ?? (booking.blocked ? 'Blocked time' : 'No name') }}
                        </dd>
                        <template v-if="booking.email">
                            <dt class="text-sm font-medium text-zinc-500 dark:text-zinc-300">Email</dt>
                            <dd class="min-w-0">
                                <Link
                                    class="relative inline-block touch-target-y break-words"
                                    :href="emailLink(booking.email)"
                                    external
                                    >{{ booking.email }}</Link
                                >
                            </dd>
                        </template>
                        <template v-if="booking.phone">
                            <dt class="text-sm font-medium text-zinc-500 dark:text-zinc-300">Phone</dt>
                            <dd>
                                <Link
                                    v-if="phoneLink(booking.phone)"
                                    class="relative inline-block touch-target-y"
                                    :href="phoneLink(booking.phone)"
                                    external
                                    >{{ booking.phone }}</Link
                                >
                                <template v-else>{{ booking.phone }}</template>
                            </dd>
                        </template>
                        <template v-if="booking.order">
                            <dt class="text-sm font-medium text-zinc-500 dark:text-zinc-300">Order</dt>
                            <dd>
                                <PageLink
                                    v-if="booking.order.url"
                                    :href="booking.order.url"
                                    class="relative inline-block touch-target-y underline"
                                    >{{ booking.order.reference }}</PageLink
                                >
                                <template v-else>{{ booking.order.reference }}</template>
                            </dd>
                        </template>
                    </dl>
                </section>

                <template v-if="booking.notes">
                    <Separator />
                    <section class="grid gap-2">
                        <Heading :level="2">Notes</Heading>
                        <Text class="mt-4 leading-relaxed whitespace-pre-line">{{ booking.notes }}</Text>
                    </section>
                </template>

                <Text size="sm" variant="subtle">
                    Reference {{ booking.reference }} · {{ booking.by_staff ? 'Added by staff' : 'Booked online' }}
                    <template v-if="booking.locale"> · {{ booking.locale }}</template>
                </Text>
            </div>

            <div class="mb-10 md:col-span-2 md:mb-0" data-side-card>
                <Card class="flex flex-col gap-6 md:sticky md:top-24">
                    <div v-if="canMove || booking.email" class="grid gap-4">
                        <Button
                            v-if="canMove"
                            variant="primary"
                            icon="arrows-right-left"
                            class="w-full"
                            @click="openMove"
                            >Move</Button
                        >
                        <Button
                            v-if="booking.email"
                            :href="emailLink(booking.email)"
                            external
                            :variant="canMove ? 'filled' : 'primary'"
                            icon="envelope"
                            class="w-full"
                            >Email</Button
                        >
                    </div>
                    <div class="flex flex-wrap gap-4">
                        <Button :href="listUrl('/admin/bookings')" variant="filled" icon="arrow-left" class="flex-1"
                            >Back</Button
                        >
                        <ModalTrigger v-if="canCancel && can.edit" name="cancel-booking">
                            <Button icon="x-mark" class="flex-1 text-red-600 dark:text-red-300">Cancel booking</Button>
                        </ModalTrigger>
                        <ModalTrigger v-else-if="!canCancel && booking.can_delete && can.delete" name="delete-booking">
                            <Button icon="trash" class="flex-1 text-red-600 dark:text-red-300">Delete</Button>
                        </ModalTrigger>
                    </div>
                    <Text size="sm">{{
                        booking.cancelled_at
                            ? `Cancelled ${relativeTime(booking.cancelled_at)}`
                            : `Booked ${relativeTime(booking.created_at)}`
                    }}</Text>
                </Card>
            </div>
        </div>

        <Modal v-if="!canCancel && booking.can_delete && can.delete" name="delete-booking" heading="Delete booking">
            <Text>Are you sure you want to delete this booking? This cannot be undone.</Text>
            <div class="mt-6 flex gap-3">
                <Spacer />
                <ModalClose>
                    <Button variant="ghost">Cancel</Button>
                </ModalClose>
                <Button variant="danger" :loading="sending === 'delete'" @click="destroy">Delete</Button>
            </div>
        </Modal>

        <CancelBooking
            v-if="canCancel && can.edit"
            :name="booking.name"
            :email="booking.email"
            :emails="emails_customers"
            :refundable="booking.order?.refundable ?? false"
            :sending="sending === 'cancel'"
            @confirm="cancel"
        />

        <Modal v-if="can.edit" name="reschedule-booking" heading="Move booking" class="w-full md:max-w-md">
            <form class="space-y-6" data-move-booking @submit.prevent="move">
                <div class="grid items-start gap-4 sm:grid-cols-2">
                    <DatePicker v-model="moving.day" label="Day" :error="moving.errors.day" />
                    <TimePicker
                        v-model="moving.time"
                        :interval="15"
                        :taken="taken"
                        label="Time"
                        :error="clash ?? moving.errors.time"
                    />
                </div>
                <Text>Times are in {{ booking.timezone }}.</Text>
                <Text v-if="emails_customers && booking.email">The customer gets an email with the new time.</Text>
                <Text v-else-if="booking.name"
                    >{{ booking.name }} won’t get an email about the new time, because
                    {{ noEmailReason(booking.email) }}. Let them know yourself.</Text
                >
                <div class="flex gap-2">
                    <Spacer />
                    <ModalClose>
                        <Button variant="ghost">Cancel</Button>
                    </ModalClose>
                    <Button type="submit" variant="primary" :loading="moving.processing">Move booking</Button>
                </div>
            </form>
        </Modal>
    </AdminLayout>
</template>
