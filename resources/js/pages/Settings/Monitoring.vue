<script setup lang="ts">
import { Deferred, router, useForm, usePoll } from '@inertiajs/vue3';
import Skeleton from '@/components/admin/Skeleton.vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { warnWhenDirty } from '@/lib/dirty';
import { relativeTime } from '@/lib/time';
import { Breadcrumbs, BreadcrumbsItem, Button, Heading, Icon, Input, Separator, Text } from '@/components/ui';

interface Health {
    shows_warnings: boolean;
    scheduler_running: boolean;
    scheduler_last_ran: string | null;
    waiting_jobs: number;
    failed_jobs: number;
}

const props = defineProps<{
    sentry: { hint: string | null; env_hint: string | null; traces_sample_rate: string };
    health?: Health;
}>();

const base = '/admin/settings/monitoring/sentry';
const dsnExample = 'https://…@o0.ingest.sentry.io/0';
const form = useForm({ sentry_dsn: '', sentry_traces_sample_rate: props.sentry.traces_sample_rate });

warnWhenDirty(() => form.isDirty && !form.processing);
usePoll(30_000, { only: ['health'] });

function update(): void {
    form.put(base, {
        preserveScroll: true,
        onSuccess: () => {
            form.defaults({ sentry_dsn: '', sentry_traces_sample_rate: form.sentry_traces_sample_rate });
            form.reset();
        },
    });
}

function remove(): void {
    router.delete(base, { preserveScroll: true });
}

function sendTest(): void {
    router.post(`${base}/test`, {}, { preserveScroll: true });
}
</script>

<template>
    <AdminLayout title="Monitoring">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>Monitoring</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <div class="max-w-xl space-y-12">
            <section class="space-y-4" data-health>
                <div>
                    <Heading size="lg">Background work</Heading>
                    <Text class="mt-2">The scheduler and queue that send email, run backups and finish imports.</Text>
                </div>

                <Deferred data="health">
                    <template #fallback>
                        <div class="grid gap-3">
                            <Skeleton v-for="index in 3" :key="index" class="h-6" />
                        </div>
                    </template>
                    <ul v-if="health" class="divide-y divide-zinc-100 dark:divide-white/5">
                        <li class="flex items-center gap-3 py-2.5" data-scheduler>
                            <Icon
                                :name="health.scheduler_running ? 'check-circle' : 'exclamation-triangle'"
                                variant="mini"
                                :class="health.scheduler_running ? 'text-emerald-500' : 'text-amber-500'"
                            />
                            <Text class="flex-1">Scheduler</Text>
                            <Text size="sm" variant="subtle">{{
                                health.scheduler_last_ran
                                    ? `Last ran ${relativeTime(health.scheduler_last_ran)}`
                                    : 'Has never run'
                            }}</Text>
                        </li>
                        <li class="flex items-center gap-3 py-2.5" data-waiting-jobs>
                            <Icon
                                :name="health.waiting_jobs === 0 ? 'check-circle' : 'exclamation-triangle'"
                                variant="mini"
                                :class="health.waiting_jobs === 0 ? 'text-emerald-500' : 'text-amber-500'"
                            />
                            <Text class="flex-1">Waiting over 15 minutes</Text>
                            <Text size="sm" variant="subtle" class="tabular-nums">{{ health.waiting_jobs }}</Text>
                        </li>
                        <li class="flex items-center gap-3 py-2.5" data-failed-jobs>
                            <Icon
                                :name="health.failed_jobs === 0 ? 'check-circle' : 'x-circle'"
                                variant="mini"
                                :class="health.failed_jobs === 0 ? 'text-emerald-500' : 'text-red-500'"
                            />
                            <Text class="flex-1">Failed this week</Text>
                            <Button
                                v-if="health.failed_jobs > 0"
                                size="xs"
                                variant="ghost"
                                href="/admin/settings/errors"
                                >See errors</Button
                            >
                            <Text size="sm" variant="subtle" class="tabular-nums">{{ health.failed_jobs }}</Text>
                        </li>
                    </ul>
                </Deferred>
            </section>

            <Separator variant="subtle" />

            <form class="space-y-6" data-sentry @submit.prevent="update">
                <div>
                    <Heading size="lg">Sentry</Heading>
                    <Text class="mt-2">Send this site’s errors to Sentry.</Text>
                </div>

                <div class="flex items-end gap-2">
                    <Input
                        v-model="form.sentry_dsn"
                        class="flex-1"
                        type="password"
                        viewable
                        label="DSN"
                        :description="sentry.hint ? 'Leave blank to keep the saved DSN.' : undefined"
                        :placeholder="sentry.hint ?? sentry.env_hint ?? dsnExample"
                        :error="form.errors.sentry_dsn"
                    />
                    <Button v-if="sentry.hint" @click="remove">Remove</Button>
                </div>
                <Text v-if="!sentry.hint && sentry.env_hint" size="sm" variant="subtle"
                    >Using the DSN from the .env file.</Text
                >

                <Input
                    v-model="form.sentry_traces_sample_rate"
                    type="number"
                    step="any"
                    min="0"
                    max="1"
                    label="Traces sample rate"
                    description="Share of requests to trace, from 0 to 1. Leave blank to send errors only."
                    :error="form.errors.sentry_traces_sample_rate"
                />

                <div class="flex items-center gap-2">
                    <Button type="submit" variant="primary" icon="check" :loading="form.processing">Update</Button>
                    <Button :disabled="!sentry.hint && !sentry.env_hint" @click="sendTest">Send a test event</Button>
                </div>
            </form>
        </div>
    </AdminLayout>
</template>
