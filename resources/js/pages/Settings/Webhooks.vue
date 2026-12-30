<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { ref, watch } from 'vue';
import EmptyState from '@/components/admin/EmptyState.vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import StatusBadge from '@/components/admin/StatusBadge.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { getJson } from '@/lib/http';
import { modal } from '@/lib/modals';
import { relativeTime } from '@/lib/time';
import { clearErrorsOnChange } from '@/lib/saving';
import {
    Badge,
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Checkbox,
    Description,
    Dropdown,
    FieldError,
    Input,
    Label,
    Menu,
    MenuItem,
    MenuSeparator,
    Modal,
    ModalClose,
    Spacer,
    Switch,
    Table,
    TableCell,
    TableColumn,
    TableColumns,
    TableRow,
    TableRows,
    Text,
} from '@/components/ui';

interface EventOption {
    value: string;
    label: string;
}

interface WebhookRow {
    id: number;
    name: string;
    url: string;
    events: EventOption[];
    active: boolean;
    last_status: number | null;
    last_error: string | null;
    last_delivered_at: string | null;
    secret: string | null;
}

interface Delivery {
    id: number;
    event: string;
    created_at: string;
    succeeded: boolean;
    error: string | null;
}

const props = defineProps<{
    webhooks: WebhookRow[];
    events: EventOption[];
    new_secret: string | null;
    can_edit: boolean;
}>();

const base = '/admin/settings/webhooks';
const editing = ref<WebhookRow | null>(null);
const form = useForm<{ name: string; url: string; events: string[]; active: boolean }>({
    name: '',
    url: '',
    events: [],
    active: true,
});
clearErrorsOnChange(form, () => form.data());

function add(): void {
    editing.value = null;
    form.defaults({ name: '', url: '', events: ['submission.created'], active: true });
    form.reset();
    form.clearErrors();
    modal('webhook-form').show();
}

function edit(row: WebhookRow): void {
    editing.value = row;
    form.defaults({ name: row.name, url: row.url, events: row.events.map((event) => event.value), active: row.active });
    form.reset();
    form.clearErrors();
    modal('webhook-form').show();
}

function save(): void {
    const options = { preserveScroll: true, onSuccess: () => modal('webhook-form').close() };

    if (editing.value) {
        form.put(`${base}/${editing.value.id}`, options);
    } else {
        form.post(base, options);
    }
}

watch(
    () => props.webhooks,
    (rows) => {
        if (editing.value) {
            editing.value = rows.find((row) => row.id === editing.value?.id) ?? null;
        }
    },
);

watch(
    () => props.new_secret,
    (secret) => {
        if (secret) {
            modal('webhook-secret').show();
        }
    },
    { immediate: true },
);

function regenerateSecret(): void {
    if (editing.value) {
        router.post(`${base}/${editing.value.id}/secret`, {}, { preserveScroll: true, preserveState: true });
    }
}

function toggle(row: WebhookRow): void {
    router.post(`${base}/${row.id}/toggle`, {}, { preserveScroll: true });
}

const testing = ref<number | null>(null);

function sendTest(row: WebhookRow): void {
    testing.value = row.id;
    router.post(`${base}/${row.id}/test`, {}, { preserveScroll: true, onFinish: () => (testing.value = null) });
}

const viewing = ref<WebhookRow | null>(null);
const deliveries = ref<Delivery[] | null>(null);

async function loadDeliveries(): Promise<void> {
    if (viewing.value) {
        deliveries.value = (
            await getJson<{ deliveries: Delivery[] }>(`${base}/${viewing.value.id}/deliveries`)
        ).deliveries;
    }
}

function showDeliveries(row: WebhookRow): void {
    viewing.value = row;
    deliveries.value = null;
    modal('webhook-deliveries').show();
    void loadDeliveries();
}

function redeliver(delivery: Delivery): void {
    router.post(
        `/admin/settings/webhook-deliveries/${delivery.id}/redeliver`,
        {},
        { preserveScroll: true, onSuccess: () => void loadDeliveries() },
    );
}

const deleting = ref<WebhookRow | null>(null);

function confirmDelete(row: WebhookRow): void {
    deleting.value = row;
    modal('delete-webhook').show();
}

function destroy(): void {
    if (deleting.value) {
        router.delete(`${base}/${deleting.value.id}`, {
            preserveScroll: true,
            onFinish: () => modal('delete-webhook').close(),
        });
    }
}
</script>

<template>
    <AdminLayout title="Webhooks">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>Webhooks</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <div class="grid gap-6">
            <div class="flex flex-wrap items-start justify-between gap-4">
                <Text class="max-w-xl"
                    >Send form messages, newsletter sign-ups and orders to another app the moment they happen — Zapier,
                    Make, n8n or your own CRM.</Text
                >
                <Button
                    v-if="can_edit && webhooks.length > 0"
                    variant="primary"
                    size="sm"
                    icon="plus"
                    icon-variant="outline"
                    @click="add"
                    >Add webhook</Button
                >
            </div>

            <EmptyState
                v-if="webhooks.length === 0"
                icon="bolt"
                heading="No webhooks yet"
                text="Send site events to other services as they happen."
            >
                <Button v-if="can_edit" variant="primary" icon="plus" @click="add">Add webhook</Button>
            </EmptyState>

            <Table v-else>
                <TableColumns>
                    <TableColumn class="w-full md:w-1/2">Webhook</TableColumn>
                    <TableColumn class="w-1/2 max-md:hidden">Sends</TableColumn>
                    <TableColumn class="whitespace-nowrap max-md:hidden">Last delivery</TableColumn>
                    <TableColumn>Active</TableColumn>
                    <TableColumn class="w-12" />
                </TableColumns>
                <TableRows>
                    <TableRow v-for="row in webhooks" :key="row.id">
                        <TableCell class="max-w-0">
                            <Text variant="strong" class="truncate">{{ row.name }}</Text>
                            <Text size="sm" class="truncate" :title="row.url">{{ row.url }}</Text>
                        </TableCell>
                        <TableCell class="max-md:hidden">
                            <div class="flex flex-wrap gap-1">
                                <Badge v-for="event in row.events" :key="event.value" size="sm">{{
                                    event.label
                                }}</Badge>
                            </div>
                        </TableCell>
                        <TableCell class="max-md:hidden">
                            <StatusBadge v-if="row.last_error !== null" color="red" :title="row.last_error">{{
                                row.last_status !== null ? `Failed (${row.last_status})` : 'Failed'
                            }}</StatusBadge>
                            <template v-else-if="row.last_delivered_at">
                                <StatusBadge color="green">Delivered</StatusBadge>
                                <Text size="sm" class="mt-1">{{ relativeTime(row.last_delivered_at) }}</Text>
                            </template>
                            <Text v-else size="sm" variant="subtle">Nothing sent yet</Text>
                        </TableCell>
                        <TableCell>
                            <Switch
                                :model-value="row.active"
                                :disabled="!can_edit"
                                aria-label="Active"
                                @update:model-value="toggle(row)"
                            />
                        </TableCell>
                        <TableCell align="end">
                            <Dropdown align="end">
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
                                    <MenuItem icon="clock" @select="showDeliveries(row)">Recent deliveries</MenuItem>
                                    <template v-if="can_edit">
                                        <MenuItem
                                            icon="paper-airplane"
                                            :disabled="testing === row.id"
                                            @select="sendTest(row)"
                                            >Send test</MenuItem
                                        >
                                        <MenuItem icon="pencil" @select="edit(row)">Edit</MenuItem>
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
        </div>

        <Modal name="webhook-deliveries" heading="Recent deliveries" class="w-full md:max-w-2xl">
            <Text v-if="deliveries === null" variant="subtle">Loading…</Text>
            <Text v-else-if="deliveries.length === 0" variant="subtle">Nothing sent yet.</Text>
            <div v-else class="divide-y divide-zinc-200 dark:divide-white/10">
                <div
                    v-for="delivery in deliveries"
                    :key="delivery.id"
                    class="flex items-start justify-between gap-4 py-3"
                >
                    <div class="grid min-w-0 gap-1">
                        <div class="flex flex-wrap items-center gap-2">
                            <StatusBadge v-if="delivery.succeeded" color="green">Delivered</StatusBadge>
                            <StatusBadge v-else-if="delivery.error !== null" color="red">Failed</StatusBadge>
                            <StatusBadge v-else>Waiting</StatusBadge>
                            <Text variant="strong">{{ delivery.event }}</Text>
                            <Text size="sm">{{ delivery.created_at }}</Text>
                        </div>
                        <Text v-if="delivery.error !== null" size="sm" class="break-words">{{ delivery.error }}</Text>
                    </div>
                    <Button v-if="!delivery.succeeded && can_edit" size="sm" @click="redeliver(delivery)"
                        >Send again</Button
                    >
                </div>
            </div>
        </Modal>

        <template v-if="can_edit">
            <Modal name="webhook-form" :heading="editing ? 'Edit webhook' : 'Add a webhook'" class="w-full md:max-w-lg">
                <form class="grid gap-6" novalidate @submit.prevent="save">
                    <Input v-model="form.name" label="Name" placeholder="Zapier" :error="form.errors.name" autofocus />
                    <Input
                        v-model="form.url"
                        type="url"
                        label="Address"
                        placeholder="https://hooks.zapier.com/…"
                        :error="form.errors.url"
                    />

                    <div class="grid gap-3">
                        <Label>Send</Label>
                        <Checkbox
                            v-for="event in events"
                            :key="event.value"
                            v-model="form.events"
                            :value="event.value"
                            :label="event.label"
                        />
                        <FieldError v-if="form.errors.events" :message="form.errors.events" />
                    </div>

                    <Switch v-model="form.active" label="Active" align="left" />

                    <div v-if="editing?.secret" class="grid gap-2">
                        <Label>Signing secret</Label>
                        <Description
                            >Check the X-Wire-Up-Signature header with this secret to make sure a request came from this
                            site.</Description
                        >
                        <div class="flex items-center gap-2">
                            <Input
                                :model-value="editing.secret"
                                type="password"
                                readonly
                                viewable
                                copyable
                                class="flex-1"
                            />
                            <Button type="button" @click="regenerateSecret">Regenerate</Button>
                        </div>
                    </div>

                    <div class="flex">
                        <Spacer />
                        <Button type="submit" variant="primary" :loading="form.processing">Save</Button>
                    </div>
                </form>
            </Modal>

            <Modal
                name="webhook-secret"
                heading="Webhook added"
                class="w-full md:max-w-lg"
                :dismissible="false"
                :closable="false"
            >
                <div class="grid gap-6">
                    <Text
                        >Every request is signed with this secret in the X-Wire-Up-Signature header. Copy it into the
                        app that receives the webhook. You can see it again by editing the webhook.</Text
                    >
                    <Input :model-value="new_secret ?? ''" readonly copyable />
                    <div class="flex">
                        <Spacer />
                        <ModalClose>
                            <Button variant="primary">Done</Button>
                        </ModalClose>
                    </div>
                </div>
            </Modal>

            <Modal name="delete-webhook" heading="Delete webhook">
                <Text>Nothing more will be sent to this address.</Text>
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
