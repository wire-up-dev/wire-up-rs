<script setup lang="ts">
import { listUrl } from '@/lib/lists';
import { router, useForm } from '@inertiajs/vue3';
import { onMounted } from 'vue';
import BreadcrumbsMenu from '@/components/admin/BreadcrumbsMenu.vue';
import CancelOrder from '@/components/admin/CancelOrder.vue';
import StatusBadge from '@/components/admin/StatusBadge.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { modal } from '@/lib/modals';
import { useSending } from '@/lib/sending';
import {
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Callout,
    Card,
    Checkbox,
    Description,
    Heading,
    Input,
    Link,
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

interface Order {
    id: number;
    reference: string;
    status: { value: string; label: string; color: string };
    oversold: boolean;
    placed: string;
    items: { id: number; name: string; sku: string | null; url: string | null; quantity: number; amount: string }[];
    subtotal: string;
    shipping: string | null;
    shipping_method: string | null;
    tax: string | null;
    discount: string | null;
    total: string;
    refunded: string | null;
    name: string | null;
    email: string | null;
    member: boolean;
    ship_to: { name: string | null; lines: string[] } | null;
    booking: { service: string; when: string; url: string | null } | null;
    can_fulfil: boolean;
    can_unfulfil: boolean;
    fulfilled: string | null;
    pending: boolean;
    processing: boolean;
    held_until: string | null;
    can_refund: boolean;
    stripe_url: string | null;
    remaining: string;
    currency_symbol: string;
    restockable: boolean;
    refund_cancels_booking: boolean;
}

const props = defineProps<{
    order: Order;
    open_refund: boolean;
    can: { edit: boolean };
}>();

const base = `/admin/orders/${props.order.id}`;

const refunding = useForm({ amount: props.order.remaining, restock: false });

function openRefund(): void {
    refunding.amount = props.order.remaining;
    refunding.restock = false;
    refunding.clearErrors();
    modal('refund-order').show();
}

function refund(): void {
    refunding.post(`${base}/refund`, {
        preserveScroll: true,
        onSuccess: () => modal('refund-order').close(),
    });
}

const { sending, during } = useSending<'fulfil' | 'unfulfil' | 'cancel'>();

function fulfil(): void {
    router.post(`${base}/fulfil`, {}, during('fulfil'));
}

function unfulfil(): void {
    router.post(`${base}/unfulfil`, {}, during('unfulfil'));
}

function cancel(): void {
    router.post(`${base}/cancel`, {}, during('cancel', { onFinish: () => modal('cancel-order').close() }));
}

onMounted(() => {
    if (props.open_refund) {
        openRefund();
    }
});
</script>

<template>
    <AdminLayout :title="`Order ${order.reference}`">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem :href="listUrl('/admin/orders')">Orders</BreadcrumbsItem>
                <BreadcrumbsItem>{{ order.reference }}</BreadcrumbsItem>
            </Breadcrumbs>
            <BreadcrumbsMenu :title="order.reference" :parent="{ label: 'Orders', href: '/admin/orders' }" />
        </template>

        <div class="grid items-start gap-10 md:grid-cols-5">
            <div class="grid content-start gap-8 md:col-span-3">
                <Callout
                    v-if="order.oversold"
                    variant="danger"
                    icon="exclamation-triangle"
                    heading="Oversold"
                    text="This payment arrived after the checkout had expired and there was not enough stock left. Check your stock before you ship it."
                />

                <section class="grid gap-2">
                    <div class="flex items-center justify-between gap-3">
                        <Heading :level="2">Order {{ order.reference }}</Heading>
                        <StatusBadge :color="order.status.color">{{ order.status.label }}</StatusBadge>
                    </div>
                    <Description>Placed {{ order.placed }}</Description>

                    <Table class="mt-6">
                        <TableColumns>
                            <TableColumn>Item</TableColumn>
                            <TableColumn align="end">Quantity</TableColumn>
                            <TableColumn align="end">Amount</TableColumn>
                        </TableColumns>
                        <TableRows>
                            <TableRow v-for="item in order.items" :key="item.id" data-order-item>
                                <TableCell>
                                    <Link
                                        v-if="item.url"
                                        class="relative inline-block touch-target-y"
                                        :href="item.url"
                                        >{{ item.name }}</Link
                                    >
                                    <template v-else>{{ item.name }}</template>
                                    <Text v-if="item.sku" size="sm" variant="subtle">{{ item.sku }}</Text>
                                </TableCell>
                                <TableCell align="end" class="tabular-nums">{{ item.quantity }}</TableCell>
                                <TableCell align="end" class="tabular-nums">{{ item.amount }}</TableCell>
                            </TableRow>
                        </TableRows>
                    </Table>

                    <dl class="mt-6 grid grid-cols-2 gap-y-2 text-sm" data-order-totals>
                        <dt>Subtotal</dt>
                        <dd class="text-end tabular-nums">{{ order.subtotal }}</dd>
                        <template v-if="order.shipping">
                            <dt>Shipping{{ order.shipping_method ? ` · ${order.shipping_method}` : '' }}</dt>
                            <dd class="text-end tabular-nums">{{ order.shipping }}</dd>
                        </template>
                        <template v-if="order.tax">
                            <dt>Tax</dt>
                            <dd class="text-end tabular-nums">{{ order.tax }}</dd>
                        </template>
                        <template v-if="order.discount">
                            <dt>Discount</dt>
                            <dd class="text-end tabular-nums">−{{ order.discount }}</dd>
                        </template>
                        <dt class="font-semibold">Total</dt>
                        <dd class="text-end font-semibold tabular-nums">{{ order.total }}</dd>
                        <template v-if="order.refunded">
                            <dt>Refunded</dt>
                            <dd class="text-end tabular-nums">−{{ order.refunded }}</dd>
                        </template>
                    </dl>
                </section>
            </div>

            <div class="md:col-span-2" data-side-card>
                <Card class="flex flex-col gap-6 md:sticky md:top-24">
                    <div class="grid gap-1">
                        <Heading :level="2">Customer</Heading>
                        <Text>{{ order.name ?? 'Guest' }}</Text>
                        <Link
                            v-if="order.email"
                            class="relative inline-block touch-target-y text-sm break-words"
                            :href="`mailto:${order.email}`"
                            external
                            >{{ order.email }}</Link
                        >
                        <Text v-if="order.member" size="sm" variant="subtle">Signed in as a member</Text>
                    </div>

                    <div v-if="order.ship_to" class="grid gap-1" data-order-address>
                        <Heading :level="2">Ship to</Heading>
                        <Text v-if="order.ship_to.name">{{ order.ship_to.name }}</Text>
                        <Text v-for="line in order.ship_to.lines" :key="line">{{ line }}</Text>
                        <Text v-if="!order.ship_to.name && order.ship_to.lines.length === 0">No address given</Text>
                    </div>

                    <div v-if="order.booking" class="grid gap-1" data-order-booking>
                        <Heading :level="2">Booking</Heading>
                        <Text>{{ order.booking.service }}</Text>
                        <Text>{{ order.booking.when }}</Text>
                        <Link
                            v-if="order.booking.url"
                            class="relative inline-block touch-target-y text-sm"
                            :href="order.booking.url"
                            >View booking</Link
                        >
                    </div>

                    <div v-if="order.can_fulfil && can.edit" class="grid gap-3">
                        <Button
                            variant="primary"
                            icon="truck"
                            class="w-full"
                            :loading="sending === 'fulfil'"
                            @click="fulfil"
                            >Mark as fulfilled</Button
                        >
                        <Text size="sm">The customer won’t get an email about this.</Text>
                    </div>
                    <div v-else-if="order.fulfilled" class="grid gap-3">
                        <Text size="sm">Fulfilled {{ order.fulfilled }}</Text>
                        <Button
                            v-if="order.can_unfulfil && can.edit"
                            icon="arrow-uturn-left"
                            class="w-full"
                            :loading="sending === 'unfulfil'"
                            @click="unfulfil"
                            >Mark as not fulfilled</Button
                        >
                    </div>

                    <Text v-if="order.processing" size="sm"
                        >The bank hasn’t confirmed this payment yet. The status changes to Paid or Cancelled on its
                        own.{{ order.booking ? '' : ' Wait for Paid before you ship.' }}</Text
                    >

                    <template v-if="order.pending">
                        <Text size="sm"
                            >The customer has not paid yet. Their items are held until {{ order.held_until }}, then go
                            back on sale.</Text
                        >
                        <Button
                            v-if="can.edit"
                            icon="x-circle"
                            class="w-full text-red-600 dark:text-red-300"
                            @click="modal('cancel-order').show()"
                            >Cancel order</Button
                        >
                    </template>

                    <Button v-if="order.can_refund && can.edit" icon="receipt-refund" class="w-full" @click="openRefund"
                        >Refund</Button
                    >

                    <div class="grid grid-cols-2 gap-4">
                        <Button :href="listUrl('/admin/orders')" variant="filled" icon="arrow-left">Back</Button>
                        <Button
                            v-if="order.stripe_url"
                            :href="order.stripe_url"
                            external
                            target="_blank"
                            icon="arrow-top-right-on-square"
                            >Stripe</Button
                        >
                    </div>
                </Card>
            </div>
        </div>

        <CancelOrder
            v-if="order.pending && can.edit"
            :reference="order.reference"
            :sending="sending === 'cancel'"
            @confirm="cancel"
        />

        <Modal
            v-if="order.can_refund && can.edit"
            name="refund-order"
            :heading="`Refund order ${order.reference}`"
            class="w-full md:max-w-md"
        >
            <form class="space-y-6" data-refund-order novalidate @submit.prevent="refund">
                <Text>The money goes back to the card the customer paid with.</Text>
                <Input
                    v-model="refunding.amount"
                    type="number"
                    min="0.01"
                    step="0.01"
                    label="Amount"
                    :prefix="order.currency_symbol"
                    :error="refunding.errors.amount"
                />
                <Text v-if="order.refund_cancels_booking"
                    >Refunding the full amount also cancels the booking and frees the time.</Text
                >
                <Checkbox v-if="order.restockable" v-model="refunding.restock" label="Put the items back in stock" />
                <div class="flex gap-2">
                    <Spacer />
                    <ModalClose>
                        <Button variant="ghost">Cancel</Button>
                    </ModalClose>
                    <Button type="submit" variant="danger" :loading="refunding.processing">Refund</Button>
                </div>
            </form>
        </Modal>
    </AdminLayout>
</template>
