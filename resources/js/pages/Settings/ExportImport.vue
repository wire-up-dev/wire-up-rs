<script setup lang="ts">
import { router, useForm, usePoll } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { modal } from '@/lib/modals';
import { relativeTime } from '@/lib/time';
import {
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Callout,
    Description,
    FieldError,
    Heading,
    Icon,
    Input,
    Label,
    Modal,
    ModalClose,
    Separator,
    Spacer,
    Subheading,
    Switch,
    Text,
} from '@/components/ui';

interface Transfer {
    status: 'idle' | 'pending' | 'running' | 'finished' | 'failed' | 'stalled';
    bundle: string | null;
    step: string | null;
    output: string | null;
    at: string | null;
}

interface Inspection {
    problems: string[];
    accounts?: boolean;
    tables: { name: string; count: number }[];
    media: number;
    version?: string | null;
    exported_at?: string | null;
}

const props = defineProps<{
    can_edit: boolean;
    may_include_secrets: boolean;
    max_upload_megabytes: number;
    transfer: Transfer;
    inspection: Inspection | null;
}>();

const base = '/admin/settings/export-import';
const steps = ['Reading the bundle', 'Replacing site content'];
const withSecrets = ref(false);
const fileInput = ref<HTMLInputElement>();
const check = useForm<{ bundle: File | null; server_path: string }>({
    bundle: null,
    server_path: '',
});

const busy = computed(() => props.transfer.status === 'pending' || props.transfer.status === 'running');
const downloadUrl = computed(() => (withSecrets.value ? `${base}/download?secrets=1` : `${base}/download`));
const currentStep = computed(() => (props.transfer.step ? steps.indexOf(props.transfer.step) : -1));
const ready = computed(() => props.inspection !== null && props.inspection.problems.length === 0);

const { start, stop } = usePoll(3000, { only: ['transfer'] }, { autoStart: false });

watch(
    busy,
    (running) => {
        if (running) {
            start();
        } else {
            stop();
        }
    },
    { immediate: true },
);

function chooseFile(event: Event): void {
    check.bundle = (event.target as HTMLInputElement).files?.[0] ?? null;
}

function inspect(): void {
    check.post(`${base}/inspect`, {
        forceFormData: true,
        preserveScroll: true,
        onSuccess: () => {
            check.reset();
            if (fileInput.value) {
                fileInput.value.value = '';
            }
        },
    });
}

function startImport(): void {
    router.post(`${base}/import`, {}, { preserveScroll: true, onSuccess: () => modal('confirm-import').close() });
}

function forgetInspection(): void {
    router.delete(`${base}/inspection`, { preserveScroll: true });
}

function dismiss(): void {
    router.delete(`${base}/state`, { preserveScroll: true });
}
</script>

<template>
    <AdminLayout title="Export / Import">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>Export / Import</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <div class="max-w-xl space-y-10">
            <section class="space-y-6" data-export>
                <div>
                    <Heading size="lg" :level="2">Export this site</Heading>
                    <Subheading
                        >Pages, records, media, menus and design in one file you can move to another
                        install.</Subheading
                    >
                </div>

                <Switch
                    v-if="may_include_secrets"
                    v-model="withSecrets"
                    align="left"
                    label="Include secrets, accounts and history"
                    description="For moving this site. The file then holds passwords and personal data, so keep it private."
                />

                <Button v-if="can_edit" :href="downloadUrl" variant="primary" icon="arrow-down-tray" download
                    >Download bundle</Button
                >
            </section>

            <Separator variant="subtle" />

            <section class="space-y-6" data-import>
                <div>
                    <Heading size="lg" :level="2">Import a site</Heading>
                    <Subheading
                        >Replaces everything on this site. Accounts and the inbox are replaced only when the bundle
                        carries them.</Subheading
                    >
                </div>

                <Callout v-if="busy" icon="arrow-path" variant="secondary" data-transfer-running>
                    <template #heading>Importing {{ transfer.bundle }}…</template>
                    <Text v-if="transfer.status === 'pending'"
                        >Waiting for the scheduler to start the import. This takes up to a minute.</Text
                    >
                    <ol v-else class="mt-1 grid gap-1.5">
                        <li v-for="(step, index) in steps" :key="step" class="flex items-center gap-2">
                            <Icon
                                :name="
                                    index < currentStep
                                        ? 'check-circle'
                                        : index === currentStep
                                          ? 'arrow-path'
                                          : 'clock'
                                "
                                variant="mini"
                                :class="
                                    index < currentStep
                                        ? 'text-emerald-500'
                                        : index === currentStep
                                          ? 'animate-spin text-zinc-400'
                                          : 'text-zinc-400'
                                "
                            />
                            <Text
                                :class="index === currentStep ? 'font-medium text-zinc-800 dark:text-white' : undefined"
                                >{{ step }}</Text
                            >
                        </li>
                    </ol>
                </Callout>

                <Callout
                    v-else-if="transfer.status === 'finished'"
                    icon="check-circle"
                    variant="success"
                    :heading="`Imported ${transfer.bundle}`"
                    data-transfer-finished
                >
                    {{ transfer.output }}
                    <template #actions>
                        <Button v-if="can_edit" size="sm" variant="ghost" @click="dismiss">Dismiss</Button>
                    </template>
                </Callout>

                <Callout
                    v-else-if="transfer.status === 'failed' || transfer.status === 'stalled'"
                    icon="exclamation-triangle"
                    variant="danger"
                    :heading="
                        transfer.status === 'stalled'
                            ? 'The import stopped responding. Is the scheduler running?'
                            : `Importing ${transfer.bundle} failed`
                    "
                    data-transfer-failed
                >
                    <pre
                        v-if="transfer.output"
                        class="mt-2 max-h-64 overflow-auto rounded-lg bg-zinc-900 p-3 text-xs whitespace-pre-wrap text-zinc-100"
                        >{{ transfer.output }}</pre>
                    <template #actions>
                        <Button v-if="can_edit" size="sm" variant="ghost" @click="dismiss">Dismiss</Button>
                    </template>
                </Callout>

                <template v-if="can_edit && !busy">
                    <form v-if="!inspection" class="space-y-6" @submit.prevent="inspect">
                        <div class="grid gap-2">
                            <Label for="bundle-file">Bundle file</Label>
                            <input
                                id="bundle-file"
                                ref="fileInput"
                                :aria-invalid="check.errors.bundle ? 'true' : undefined"
                                :aria-describedby="check.errors.bundle ? 'bundle-file-error' : undefined"
                                type="file"
                                accept=".zip,application/zip"
                                class="block w-full text-sm text-zinc-700 file:me-3 file:rounded-lg file:border-0 file:bg-zinc-800/5 file:px-3 file:py-2 file:text-sm pointer-coarse:file:py-2.5 file:font-medium file:text-zinc-800 hover:file:bg-zinc-800/10 dark:text-zinc-300 dark:file:bg-white/10 dark:file:text-white dark:hover:file:bg-white/20"
                                @change="chooseFile"
                            />
                            <Description
                                >Up to {{ max_upload_megabytes }} MB. For anything larger, copy the file onto the server
                                and use the path below.</Description
                            >
                            <div
                                v-if="check.progress"
                                class="h-1.5 overflow-hidden rounded-full bg-zinc-100 dark:bg-white/10"
                            >
                                <div
                                    class="h-full rounded-full bg-sky-500 transition-[width]"
                                    :style="{ width: `${check.progress.percentage ?? 0}%` }"
                                />
                            </div>
                            <FieldError id="bundle-file-error" :message="check.errors.bundle" />
                        </div>

                        <Input
                            v-model="check.server_path"
                            label="Or a path on the server"
                            placeholder="storage/app/transfers/site.zip"
                            :error="check.errors.server_path"
                        />

                        <Button type="submit" icon="magnifying-glass" variant="filled" :loading="check.processing"
                            >Check bundle</Button
                        >
                    </form>

                    <div
                        v-else
                        class="space-y-4 rounded-lg border border-zinc-200 p-4 dark:border-white/10"
                        data-inspection
                    >
                        <div class="flex items-start gap-3">
                            <div class="min-w-0 flex-1">
                                <Heading :level="3">Bundle contents</Heading>
                                <Text v-if="inspection.exported_at" size="sm" variant="subtle"
                                    >Exported {{ relativeTime(inspection.exported_at)
                                    }}<template v-if="inspection.version">
                                        from Wire Up {{ inspection.version }}</template
                                    ></Text
                                >
                            </div>
                            <Button
                                size="sm"
                                variant="ghost"
                                icon="x-mark"
                                aria-label="Close"
                                @click="forgetInspection"
                            />
                        </div>

                        <div v-if="inspection.problems.length" class="grid gap-1">
                            <Text
                                v-for="problem in inspection.problems"
                                :key="problem"
                                class="text-red-600 dark:text-red-300"
                                >{{ problem }}</Text
                            >
                        </div>
                        <div v-else class="grid gap-1 sm:grid-cols-2">
                            <Text v-for="table in inspection.tables" :key="table.name" class="tabular-nums"
                                >{{ table.count }} {{ table.name }}</Text
                            >
                            <Text class="tabular-nums">{{ inspection.media }} media files</Text>
                        </div>

                        <Button
                            v-if="ready"
                            variant="danger"
                            icon="arrow-up-tray"
                            @click="modal('confirm-import').show()"
                            >Replace this site</Button
                        >
                    </div>
                </template>
            </section>
        </div>

        <Modal name="confirm-import" heading="Replace this site?" class="md:w-96">
            <Text
                >Every page, record, media item and setting is deleted and rebuilt from the bundle. This cannot be
                undone.</Text
            >
            <Text v-if="inspection?.accounts" class="mt-3" data-accounts-warning
                >Every account is replaced too, so you will be signed out. Sign in again with your account from the
                bundle.</Text
            >
            <div class="mt-6 flex gap-2">
                <Spacer />
                <ModalClose>
                    <Button variant="ghost">Cancel</Button>
                </ModalClose>
                <Button variant="danger" @click="startImport">Replace site</Button>
            </div>
        </Modal>
    </AdminLayout>
</template>
