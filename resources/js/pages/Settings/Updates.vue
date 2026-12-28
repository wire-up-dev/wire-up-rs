<script setup lang="ts">
import { router, usePoll } from '@inertiajs/vue3';
import { computed, nextTick, onMounted, ref, watch } from 'vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { modal } from '@/lib/modals';
import { relativeTime } from '@/lib/time';
import {
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Callout,
    Heading,
    Link,
    Modal,
    ModalClose,
    Separator,
    Spacer,
    Subheading,
    Switch,
    Text,
} from '@/components/ui';

interface UpdateState {
    status: 'idle' | 'pending' | 'running' | 'finished' | 'failed' | 'stalled';
    tag: string | null;
    step: string | null;
    output: string | null;
    site_down: boolean;
    rolled_back_to: string | null;
}

const props = defineProps<{
    can_edit: boolean;
    current: string;
    available: string | null;
    notes: { version: string; notes: string[] }[];
    checked_at: string | null;
    held_back: string | null;
    auto_update: boolean;
    state: UpdateState;
}>();

const base = '/admin/settings/updates';
const checking = ref(false);
const autoUpdate = ref(props.auto_update);
const expanded = ref(false);
const overflowing = ref(false);
const notesList = ref<HTMLElement | null>(null);
const busy = computed(() => props.state.status === 'pending' || props.state.status === 'running');

const interrupted = ref(false);

const poll = usePoll(
    3000,
    {
        only: ['state', 'current', 'available', 'notes'],
        onSuccess: () => {
            interrupted.value = false;
        },
        onHttpException: () => {
            interrupted.value = true;

            return false;
        },
        onNetworkError: () => {
            interrupted.value = true;

            return false;
        },
    },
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

watch(
    () => props.notes,
    async () => {
        await nextTick();
        overflowing.value = !!notesList.value && notesList.value.scrollHeight > notesList.value.clientHeight + 1;
    },
);

onMounted(() => {
    overflowing.value = !!notesList.value && notesList.value.scrollHeight > notesList.value.clientHeight + 1;
});

function checkNow(): void {
    router.post(
        `${base}/check`,
        {},
        {
            preserveScroll: true,
            onStart: () => (checking.value = true),
            onFinish: () => (checking.value = false),
        },
    );
}

function startUpdate(): void {
    router.post(
        `${base}/run`,
        {},
        {
            preserveScroll: true,
            only: ['state', 'flash'],
            onFinish: () => modal('confirm-update').close(),
        },
    );
}

function dismiss(): void {
    router.delete(`${base}/state`, { preserveScroll: true, only: ['state'] });
}

function askAutoUpdate(enabled: boolean): void {
    autoUpdate.value = enabled;
    modal('confirm-auto-update').show();
}

function confirmAutoUpdate(): void {
    router.put(
        `${base}/auto`,
        { enabled: autoUpdate.value },
        { preserveScroll: true, onFinish: () => modal('confirm-auto-update').close() },
    );
}

function cancelAutoUpdate(): void {
    autoUpdate.value = props.auto_update;
    modal('confirm-auto-update').close();
}

function reload(): void {
    window.location.reload();
}
</script>

<template>
    <AdminLayout title="Updates">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>Updates</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <div class="max-w-2xl space-y-10">
            <div class="space-y-6">
                <div>
                    <Heading size="lg" data-current-version :level="2">Current version {{ current }}</Heading>
                    <Subheading>Releases are checked once a day at midnight.</Subheading>
                </div>

                <div class="space-y-3">
                    <Button
                        v-if="can_edit"
                        size="sm"
                        icon="arrow-path"
                        :loading="checking"
                        data-check-now
                        @click="checkNow"
                        >Check now</Button
                    >
                    <Text data-last-checked>{{
                        checked_at ? `Last checked ${relativeTime(checked_at)}` : 'Not checked yet'
                    }}</Text>
                    <Text v-if="held_back" data-held-back
                        >{{ held_back }} is out and will be offered once its files are ready.</Text
                    >
                </div>
            </div>

            <Callout
                v-if="busy"
                icon="arrow-path"
                variant="secondary"
                :heading="`Updating to ${state.tag}…`"
                data-updating
            >
                {{ state.step ?? 'Waiting for the queue to start the update.' }}
                <p v-if="interrupted" class="mt-2" data-update-interrupted>
                    The admin is switching to the new version, so this page may not refresh for a moment.
                    <Link @click="reload">Reload</Link>
                </p>
            </Callout>

            <Callout
                v-else-if="state.status === 'finished'"
                icon="check-circle"
                variant="success"
                :heading="`Updated to ${state.tag}.`"
                data-update-finished
            >
                <template v-if="can_edit" #actions>
                    <Button size="sm" variant="ghost" @click="dismiss">Dismiss</Button>
                </template>
            </Callout>

            <Callout
                v-else-if="state.status === 'failed'"
                icon="exclamation-triangle"
                variant="danger"
                :heading="`Update to ${state.tag} failed at: ${state.step}`"
                data-update-failed
            >
                <template v-if="state.rolled_back_to">
                    The site was put back on {{ state.rolled_back_to }} and is live again.
                </template>
                <template v-else>The public site stayed live. Fix the issue on the server, then update again.</template>
                <pre
                    v-if="state.output"
                    class="mt-2 max-h-64 overflow-auto rounded-lg bg-zinc-900 p-3 text-xs whitespace-pre-wrap text-zinc-100"
                    >{{ state.output }}</pre>
                <template v-if="can_edit" #actions>
                    <Button size="sm" variant="ghost" @click="dismiss">Dismiss</Button>
                </template>
            </Callout>

            <Callout
                v-else-if="state.status === 'stalled'"
                icon="exclamation-triangle"
                variant="warning"
                heading="The update has not reported progress."
                data-update-stalled
            >
                Check that the scheduler runs every minute on the server.
                <template v-if="can_edit" #actions>
                    <Button size="sm" variant="ghost" @click="dismiss">Dismiss</Button>
                </template>
            </Callout>

            <div v-if="available && !busy" class="space-y-6" data-update-available>
                <div>
                    <Heading size="lg" :level="2">Update available</Heading>
                    <Subheading>{{ available }} is ready to install.</Subheading>
                </div>

                <div v-if="notes.length" class="space-y-2">
                    <div
                        ref="notesList"
                        data-release-notes
                        class="space-y-4 overflow-hidden"
                        :class="{ 'max-h-40': !expanded, 'mask-b-from-40%': overflowing && !expanded }"
                    >
                        <div v-for="section in notes" :key="section.version">
                            <Heading :level="3">{{ section.version }}</Heading>
                            <ul class="mt-1 list-disc space-y-1 ps-5 text-sm text-zinc-600 dark:text-zinc-300">
                                <li v-for="(note, index) in section.notes" :key="index">{{ note }}</li>
                            </ul>
                        </div>
                    </div>
                    <Button v-if="overflowing" size="sm" variant="ghost" class="-ms-2" @click="expanded = !expanded">{{
                        expanded ? 'Show less' : 'Show all changes'
                    }}</Button>
                </div>
                <Text v-else>No release notes.</Text>

                <Button
                    v-if="can_edit"
                    variant="primary"
                    icon="arrow-down-tray"
                    data-update-now
                    @click="modal('confirm-update').show()"
                    >Update now</Button
                >
            </div>

            <template v-if="can_edit">
                <Separator variant="subtle" />

                <Switch
                    :model-value="autoUpdate"
                    align="left"
                    label="Automatic updates"
                    description="Install new releases automatically after the daily check."
                    data-auto-update
                    @update:model-value="askAutoUpdate"
                />
            </template>
        </div>

        <Modal name="confirm-update" :heading="`Update to ${available}?`" class="w-full md:max-w-md">
            <Text>The site stays online. Wire Up restarts on the new version when the update finishes.</Text>
            <div class="mt-6 flex gap-3">
                <Spacer />
                <ModalClose>
                    <Button variant="ghost">Cancel</Button>
                </ModalClose>
                <Button variant="primary" data-confirm-update @click="startUpdate">Update</Button>
            </div>
        </Modal>

        <Modal
            name="confirm-auto-update"
            :heading="autoUpdate ? 'Enable automatic updates?' : 'Disable automatic updates?'"
            :dismissible="false"
            class="w-full md:max-w-md"
        >
            <Text>{{
                autoUpdate
                    ? 'New releases are installed unattended after the daily check.'
                    : 'New releases will wait for you to install them.'
            }}</Text>
            <div class="mt-6 flex gap-3">
                <Spacer />
                <Button variant="ghost" @click="cancelAutoUpdate">Cancel</Button>
                <Button variant="primary" data-confirm-auto-update @click="confirmAutoUpdate">{{
                    autoUpdate ? 'Enable' : 'Disable'
                }}</Button>
            </div>
        </Modal>
    </AdminLayout>
</template>
