<script setup lang="ts">
import { Deferred, router, useForm, usePoll } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';
import Skeleton from '@/components/admin/Skeleton.vue';
import EmptyState from '@/components/admin/EmptyState.vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import StatusBadge from '@/components/admin/StatusBadge.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { useClock } from '@/lib/clock';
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
    Icon,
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
    Tooltip,
} from '@/components/ui';

interface BackupRow {
    file: string;
    kind: 'automatic' | 'manual' | 'update';
    bytes: number;
    created_at: string;
}

interface OffsiteState {
    status: 'copying' | 'failed' | 'stalled';
    file: string | null;
    output: string | null;
}

interface OffsiteSettings {
    connected: boolean;
    location: string;
    hint: string;
    keep: number;
    form: { endpoint: string; region: string; bucket: string; folder: string; access_key: string };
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
    scheduler_running: boolean;
    developer: boolean;
    backups?: BackupRow[];
    disk?: { used: number; free: number | null };
    offsite: OffsiteSettings;
    offsite_state: OffsiteState | null;
    offsite_files?: BackupRow[] | null;
}>();

const base = '/admin/settings/backups';
const endpointExample = 'https://…r2.cloudflarestorage.com';
const form = useForm({ ...props.settings });
const offsiteForm = useForm({
    enabled: props.offsite.connected,
    ...props.offsite.form,
    secret_key: '',
    keep: props.offsite.keep,
});
const copying = computed(() => props.offsite_state?.status === 'copying');
const busy = computed(() => props.state.status === 'pending' || props.state.status === 'running' || copying.value);
const working = computed(() => props.state.status === 'running' || copying.value);
const rows = computed(() => {
    const remote = new Map((props.offsite_files ?? []).map((row) => [row.file, row]));
    const merged = (props.backups ?? []).map((row) => ({ ...row, local: true, offsite: remote.delete(row.file) }));

    return [...merged, ...[...remote.values()].map((row) => ({ ...row, local: false, offsite: true }))].sort((a, b) =>
        `${b.created_at}${b.file}`.localeCompare(`${a.created_at}${a.file}`),
    );
});
const deleting = ref<BackupRow | null>(null);

const kinds: Record<BackupRow['kind'], { label: string; color: string }> = {
    automatic: { label: 'Automatic', color: 'sky' },
    manual: { label: 'Manual', color: 'green' },
    update: { label: 'Before update', color: 'zinc' },
};

const clock = useClock();

warnWhenDirty(() => (form.isDirty && !form.processing) || (offsiteForm.isDirty && !offsiteForm.processing));

const poll = usePoll(
    3000,
    { only: ['state', 'scheduler_running', 'backups', 'disk', 'offsite_state', 'offsite_files'] },
    { autoStart: false },
);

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

function saveOffsite(): void {
    offsiteForm.put(`${base}/offsite`, {
        preserveScroll: true,
        onSuccess: () => {
            offsiteForm.secret_key = '';
            offsiteForm.defaults();
        },
    });
}

function testOffsite(): void {
    offsiteForm.post(`${base}/offsite/test`, { preserveScroll: true });
}

function retryOffsite(): void {
    router.post(`${base}/offsite/retry`, {}, { preserveScroll: true, only: ['offsite_state'] });
}

function dismissOffsite(): void {
    router.delete(`${base}/offsite/state`, { preserveScroll: true, only: ['offsite_state'] });
}

function downloadUrl(row: { file: string; local: boolean }): string {
    return row.local ? `${base}/${row.file}/download` : `${base}/offsite/${row.file}/download`;
}

function backUpNow(): void {
    router.post(`${base}/run`, {}, { preserveScroll: true, only: ['state', 'scheduler_running', 'flash'] });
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
            <form class="space-y-6" data-backup-settings novalidate @submit.prevent="update">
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
                        <div class="h-10 sm:h-5"><Skeleton class="h-5 w-72" /></div>
                    </template>
                    <Text v-if="disk" class="min-h-10 sm:min-h-5" data-disk>
                        Backups use {{ readableSize(disk.used)
                        }}<template v-if="disk.free !== null"
                            >, and {{ readableSize(disk.free) }} is free on this server</template
                        >.
                    </Text>
                </Deferred>

                <Button v-if="can_edit" type="submit" variant="primary" :loading="form.processing">Save</Button>
            </form>

            <Separator variant="subtle" />

            <form class="space-y-6" data-offsite-settings novalidate @submit.prevent="saveOffsite">
                <Switch
                    v-model="offsiteForm.enabled"
                    align="left"
                    label="Off-site copies"
                    description="Copy every backup to Cloudflare R2, Backblaze B2, Amazon S3 or other S3-compatible storage, so losing the server doesn’t lose the backups."
                    :disabled="!can_edit"
                />

                <template v-if="offsiteForm.enabled">
                    <Text v-if="offsite.connected" data-offsite-location>
                        Every backup is also copied to {{ offsite.location }}.
                    </Text>

                    <Input
                        v-model="offsiteForm.endpoint"
                        label="Endpoint"
                        :placeholder="endpointExample"
                        description="Leave blank for Amazon S3."
                        :error="offsiteForm.errors.endpoint"
                        :disabled="!can_edit"
                    />

                    <div class="grid gap-6 sm:grid-cols-2">
                        <Input
                            v-model="offsiteForm.bucket"
                            label="Bucket"
                            :error="offsiteForm.errors.bucket"
                            :disabled="!can_edit"
                        />
                        <Input
                            v-model="offsiteForm.region"
                            label="Region"
                            :error="offsiteForm.errors.region"
                            :disabled="!can_edit"
                        />
                    </div>

                    <Input
                        v-model="offsiteForm.folder"
                        label="Folder"
                        badge="Optional"
                        description="Lets several sites share one bucket."
                        :error="offsiteForm.errors.folder"
                        :disabled="!can_edit"
                    />

                    <div class="grid gap-6 sm:grid-cols-2">
                        <Input
                            v-model="offsiteForm.access_key"
                            label="Access key ID"
                            autocomplete="off"
                            :error="offsiteForm.errors.access_key"
                            :disabled="!can_edit"
                        />
                        <Input
                            v-model="offsiteForm.secret_key"
                            type="password"
                            viewable
                            autocomplete="new-password"
                            label="Secret access key"
                            :placeholder="offsite.connected ? offsite.hint : undefined"
                            :error="offsiteForm.errors.secret_key"
                            :disabled="!can_edit"
                        />
                    </div>

                    <Input
                        v-model="offsiteForm.keep"
                        type="number"
                        min="1"
                        max="100"
                        label="Copies to keep"
                        description="Counted separately from the backups kept on this server."
                        class="sm:max-w-xs"
                        :error="offsiteForm.errors.keep"
                        :disabled="!can_edit"
                    />
                </template>

                <Text v-else-if="offsite.connected">
                    Saving turns off off-site copies and forgets the storage keys. Copies already in the bucket stay
                    there.
                </Text>

                <div v-if="can_edit && (offsiteForm.enabled || offsite.connected)" class="flex flex-wrap gap-2">
                    <Button type="submit" variant="primary" :loading="offsiteForm.processing">Save</Button>
                    <Tooltip v-if="offsiteForm.enabled" content="Writes, lists and deletes a small test file">
                        <Button :disabled="offsiteForm.processing" data-offsite-test @click="testOffsite">Test</Button>
                    </Tooltip>
                </div>
            </form>

            <Separator variant="subtle" />

            <section class="space-y-6">
                <div class="flex flex-wrap items-center justify-between gap-3">
                    <Heading size="lg" :level="2">Backups</Heading>
                    <Button
                        v-if="can_edit"
                        icon="arrow-path"
                        :held="busy"
                        :disabled="!scheduler_running"
                        data-back-up-now
                        @click="backUpNow"
                        >Back up now</Button
                    >
                </div>

                <Callout
                    v-if="!scheduler_running && !working"
                    variant="warning"
                    icon="clock"
                    heading="Backups can’t start"
                    data-backup-scheduler
                >
                    The scheduler isn’t running on the server.
                    {{
                        developer
                            ? 'It needs a cron entry that runs wireup schedule:run every minute.'
                            : 'Ask your developer to start it.'
                    }}
                </Callout>

                <Callout
                    v-else-if="busy"
                    icon="arrow-path"
                    variant="secondary"
                    heading="Backing up…"
                    data-backup-running
                >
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
                            ? 'The backup stopped responding. Is the scheduler running?'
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

                <Callout
                    v-if="offsite_state && offsite_state.status === 'copying'"
                    icon="cloud-arrow-up"
                    variant="secondary"
                    :heading="`Copying ${offsite_state.file} off-site…`"
                    data-offsite-copying
                />

                <Callout
                    v-else-if="offsite_state"
                    icon="exclamation-triangle"
                    variant="danger"
                    :heading="`Copying ${offsite_state.file} off-site failed`"
                    data-offsite-failed
                >
                    <pre
                        v-if="offsite_state.output"
                        class="mt-2 max-h-64 overflow-auto rounded-lg bg-zinc-900 p-3 text-xs whitespace-pre-wrap text-zinc-100"
                        >{{ offsite_state.output }}</pre>
                    <template v-if="can_edit" #actions>
                        <Button size="sm" variant="filled" @click="retryOffsite">Try again</Button>
                        <Button size="sm" variant="ghost" @click="dismissOffsite">Dismiss</Button>
                    </template>
                </Callout>

                <Deferred v-if="offsite.connected" data="offsite_files">
                    <template #fallback />
                    <Text v-if="offsite_files === null" variant="subtle" data-offsite-unreachable>
                        Off-site storage could not be reached, so off-site copies are not shown.
                    </Text>
                </Deferred>

                <Deferred data="backups">
                    <template #fallback>
                        <div class="grid gap-3">
                            <Skeleton v-for="index in 3" :key="index" class="h-9" />
                        </div>
                    </template>

                    <EmptyState
                        v-if="backups && rows.length === 0"
                        icon="circle-stack"
                        heading="No backups yet"
                        help="settings"
                        text="Scheduled and manual backups show up here."
                    />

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
                            <TableRow v-for="row in rows" :key="row.file" :data-backup-row="row.file">
                                <TableCell class="whitespace-nowrap">{{ clock.dateTime(row.created_at) }}</TableCell>
                                <TableCell>
                                    <StatusBadge :color="kinds[row.kind].color">{{
                                        kinds[row.kind].label
                                    }}</StatusBadge>
                                    <Text v-if="!row.local" size="sm" class="ms-2 inline" data-offsite-only
                                        >Off-site only</Text
                                    >
                                    <Tooltip v-else-if="row.offsite" content="Also copied off-site">
                                        <Icon
                                            name="cloud"
                                            variant="micro"
                                            class="ms-2 inline text-zinc-400"
                                            aria-label="Also copied off-site"
                                            data-offsite-copy
                                        />
                                    </Tooltip>
                                </TableCell>
                                <TableCell align="end" class="whitespace-nowrap tabular-nums">{{
                                    readableSize(row.bytes)
                                }}</TableCell>
                                <TableCell align="end">
                                    <Dropdown v-if="can_edit" align="end">
                                        <template #trigger>
                                            <Button
                                                variant="ghost"
                                                size="sm"
                                                icon="ellipsis-horizontal"
                                                square
                                                :aria-label="`Actions for ${row.created_at}`"
                                            />
                                        </template>
                                        <Menu>
                                            <MenuItem icon="arrow-down-tray" :href="downloadUrl(row)" external
                                                >Download</MenuItem
                                            >
                                            <template v-if="row.local && row.kind !== 'update'">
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

                <Text v-if="backups" variant="subtle" data-restore-hint>
                    <template v-if="developer">
                        To restore a backup, run on the server:
                        <code class="text-xs">wireup wireup:backup:restore &lt;file&gt;</code>
                        <template v-if="offsite.connected">
                            For a copy that is only off-site, run this first:
                            <code class="text-xs">wireup wireup:backup:fetch &lt;file&gt;</code>
                        </template>
                    </template>
                    <template v-else>To restore a backup, ask your developer.</template>
                </Text>
            </section>
        </div>

        <Modal name="delete-backup" heading="Delete backup">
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
