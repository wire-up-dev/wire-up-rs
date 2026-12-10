<script setup lang="ts">
import { Deferred, router, useForm, usePoll } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';
import Skeleton from '@/components/admin/Skeleton.vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import StatusBadge from '@/components/admin/StatusBadge.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { warnWhenDirty } from '@/lib/dirty';
import { readableSize } from '@/lib/media';
import { modal } from '@/lib/modals';
import {
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Callout,
    Dropdown,
    Heading,
    Input,
    Menu,
    MenuItem,
    MenuSeparator,
    Modal,
    ModalClose,
    Select,
    SelectOption,
    Separator,
    Spacer,
    Switch,
    Table,
    TableCell,
    TableColumn,
    TableColumns,
    TableRow,
    Text,
} from '@/components/ui';

interface BackupRow {
    file: string;
    kind: 'automatic' | 'manual' | 'update';
    bytes: number;
    created_at: string;
}

interface BackupState {
    status: 'idle' | 'pending' | 'running' | 'finished' | 'failed' | 'stalled';
    file: string | null;
    output: string | null;
}

const props = defineProps<{
    can_edit: boolean;
    settings: { enabled: boolean; frequency: 'daily' | 'weekly'; keep: number; include_files: boolean };
    state: BackupState;
    backups?: BackupRow[];
    disk?: { used: number; free: number | null };
}>();

const base = '/admin/settings/backups';
const form = useForm({ ...props.settings });
const busy = computed(() => props.state.status === 'pending' || props.state.status === 'running');
const deleting = ref<BackupRow | null>(null);

const kinds: Record<BackupRow['kind'], { label: string; color: string }> = {
    automatic: { label: 'Automatic', color: 'sky' },
    manual: { label: 'Manual', color: 'green' },
    update: { label: 'Before update', color: 'zinc' },
};

const dateFormat = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' });

warnWhenDirty(() => form.isDirty && !form.processing);

const poll = usePoll(3000, { only: ['state', 'backups', 'disk'] }, { autoStart: false });

watch(
    busy,
    (running) => {
        if (running) {
            poll.start();
        } else {
            poll.stop();
        }
    },
    { immediate: true },
);

function update(): void {
    form.put(base, { preserveScroll: true, onSuccess: () => form.defaults() });
}

function backUpNow(): void {
    router.post(`${base}/run`, {}, { preserveScroll: true, only: ['state', 'flash'] });
}

function dismiss(): void {
    router.delete(`${base}/state`, { preserveScroll: true, only: ['state'] });
}

function confirmDelete(row: BackupRow): void {
    deleting.value = row;
    modal('delete-backup').show();
}

function destroy(): void {
    if (deleting.value) {
        router.delete(`${base}/${deleting.value.file}`, {
            preserveScroll: true,
            onFinish: () => modal('delete-backup').close(),
        });
    }
}
</script>

<template>
    <AdminLayout title="Backups">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>Backups</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <div class="max-w-2xl space-y-10">
            <form class="space-y-6" data-backup-settings @submit.prevent="update">
                <Switch
                    v-model="form.enabled"
                    align="left"
                    label="Automatic backups"
                    description="Back up the database and uploaded files on a schedule. Backups take disk space."
                    :disabled="!can_edit"
                />

                <template v-if="form.enabled">
                    <div class="grid gap-6 sm:grid-cols-2">
                        <Select
                            v-model="form.frequency"
                            label="How often"
                            :error="form.errors.frequency"
                            :disabled="!can_edit"
                        >
                            <SelectOption value="daily">Daily</SelectOption>
                            <SelectOption value="weekly">Weekly</SelectOption>
                        </Select>

                        <Input
                            v-model="form.keep"
                            type="number"
                            min="1"
                            max="30"
                            label="Backups to keep"
                            :error="form.errors.keep"
                            :disabled="!can_edit"
                        />
                    </div>

                    <Switch
                        v-model="form.include_files"
                        align="left"
                        label="Include uploaded files"
                        description="Images, videos and documents from the media library."
                        :disabled="!can_edit"
                    />
                </template>

                <Deferred data="disk">
                    <template #fallback>
                        <Skeleton class="h-5 w-72" />
                    </template>
                    <Text v-if="disk" data-disk>
                        Backups use {{ readableSize(disk.used)
                        }}<template v-if="disk.free !== null"
                            >, and {{ readableSize(disk.free) }} is free on this server</template
                        >.
                    </Text>
                </Deferred>

                <Button v-if="can_edit" type="submit" variant="primary" :loading="form.processing">Save</Button>
            </form>

            <Separator variant="subtle" />

            <section class="space-y-6">
                <div class="flex flex-wrap items-center justify-between gap-3">
                    <Heading size="lg">Backups</Heading>
                    <Button v-if="can_edit" icon="arrow-path" :disabled="busy" data-back-up-now @click="backUpNow"
                        >Back up now</Button
                    >
                </div>

                <Callout v-if="busy" icon="arrow-path" variant="secondary" heading="Backing up…" data-backup-running>
                    {{
                        state.status === 'pending'
                            ? 'Waiting for the scheduler to start the backup. This takes up to a minute.'
                            : 'This can take a few minutes on a large site.'
                    }}
                </Callout>

                <Callout
                    v-else-if="state.status === 'finished'"
                    icon="check-circle"
                    variant="success"
                    heading="Backup ready"
                    data-backup-finished
                >
                    {{ state.file }}
                    <template #actions>
                        <Button v-if="can_edit" size="sm" variant="ghost" @click="dismiss">Dismiss</Button>
                    </template>
                </Callout>

                <Callout
                    v-else-if="state.status === 'failed' || state.status === 'stalled'"
                    icon="exclamation-triangle"
                    variant="danger"
                    :heading="
                        state.status === 'stalled'
                            ? 'The backup stopped responding. Is the scheduler’s cron entry running?'
                            : 'The backup failed'
                    "
                    data-backup-failed
                >
                    <pre
                        v-if="state.output"
                        class="mt-2 max-h-64 overflow-auto rounded-lg bg-zinc-900 p-3 text-xs whitespace-pre-wrap text-zinc-100"
                        >{{ state.output }}</pre>
                    <template #actions>
                        <Button v-if="can_edit" size="sm" variant="ghost" @click="dismiss">Dismiss</Button>
                    </template>
                </Callout>

                <Deferred data="backups">
                    <template #fallback>
                        <div class="grid gap-3">
                            <Skeleton v-for="index in 3" :key="index" class="h-9" />
                        </div>
                    </template>

                    <Text v-if="backups && backups.length === 0" variant="subtle">No backups yet.</Text>

                    <Table v-else-if="backups" data-backups>
                        <TableColumns>
                            <TableColumn>Date</TableColumn>
                            <TableColumn>Type</TableColumn>
                            <TableColumn align="end">Size</TableColumn>
                            <TableColumn class="w-12" />
                        </TableColumns>
                        <TransitionGroup
                            tag="tbody"
                            name="backup-row"
                            class="divide-y divide-zinc-800/10 dark:divide-white/10"
                        >
                            <TableRow v-for="row in backups" :key="row.file">
                                <TableCell class="whitespace-nowrap">{{
                                    dateFormat.format(new Date(row.created_at))
                                }}</TableCell>
                                <TableCell>
                                    <StatusBadge :color="kinds[row.kind].color">{{
                                        kinds[row.kind].label
                                    }}</StatusBadge>
                                </TableCell>
                                <TableCell align="end" class="whitespace-nowrap tabular-nums">{{
                                    readableSize(row.bytes)
                                }}</TableCell>
                                <TableCell align="end">
                                    <Dropdown v-if="can_edit" align="end">
                                        <template #trigger>
                                            <Button variant="ghost" size="sm" icon="ellipsis-horizontal" square />
                                        </template>
                                        <Menu>
                                            <MenuItem
                                                icon="arrow-down-tray"
                                                :href="`${base}/${row.file}/download`"
                                                external
                                                >Download</MenuItem
                                            >
                                            <template v-if="row.kind !== 'update'">
                                                <MenuSeparator />
                                                <MenuItem icon="trash" variant="danger" @select="confirmDelete(row)"
                                                    >Delete</MenuItem
                                                >
                                            </template>
                                        </Menu>
                                    </Dropdown>
                                </TableCell>
                            </TableRow>
                        </TransitionGroup>
                    </Table>
                </Deferred>

                <Text variant="subtle" data-restore-hint>
                    To restore a backup, run on the server:
                    <code class="text-xs">wireup wireup:backup:restore &lt;file&gt;</code>
                </Text>
            </section>
        </div>

        <Modal name="delete-backup" heading="Delete backup" class="min-w-88">
            <Text>Are you sure you want to delete this backup? This cannot be undone.</Text>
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

<style scoped>
.backup-row-enter-active,
.backup-row-leave-active {
    transition:
        opacity 0.25s ease,
        transform 0.25s ease;
}

.backup-row-enter-from,
.backup-row-leave-to {
    opacity: 0;
    transform: translateY(-0.25rem);
}
</style>
