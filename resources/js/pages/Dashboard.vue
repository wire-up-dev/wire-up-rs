<script setup lang="ts">
import { Deferred, Link as InertiaLink, router, usePoll } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';
import Skeleton from '@/components/admin/Skeleton.vue';
import StatusBadge from '@/components/admin/StatusBadge.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { relativeTime } from '@/lib/time';
import {
    Avatar,
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Callout,
    Card,
    DatePicker,
    Heading,
    Icon,
    Subheading,
    Text,
} from '@/components/ui';
import { todayValue } from '@/components/ui/date';
import type { IconName } from '@/components/ui/icons';

interface Health {
    shows_warnings: boolean;
    scheduler_running: boolean;
    scheduler_last_ran: string | null;
    waiting_jobs: number;
    failed_jobs: number;
}

interface ActivityRow {
    id: number;
    label: string;
    icon: IconName | null;
    actor: string;
    subject: string | null;
    subject_url: string | null;
    created_at: string;
}

interface Edit {
    title: string;
    type: string;
    updated_at: string;
    url: string;
    status: { label: string; color: string };
    editor: string | null;
}

const props = defineProps<{
    name: string;
    mail_missing: boolean;
    update_available: string | null;
    can_dismiss: boolean;
    shows: {
        health: boolean;
        unread: boolean;
        activity_log: boolean;
        messages: boolean;
        messages_count: boolean;
        bookings: boolean;
        orders: boolean;
        online_users: boolean;
    };
    period: { start: string; end: string };
    health?: Health | null;
    stats?: { published: number; unread: number | null; media_count: number; media_size: string; online: number };
    content?: { key: string; name: string; icon: IconName; total: number; published: number | null; url: string }[];
    activity?: ActivityRow[] | Edit[];
    messages?:
        | { id: number; sender: string; summary: string; unread: boolean; created_at: string; url: string }[]
        | null;
    bookings?: { id: number; label: string; service: string; when: string; url: string }[] | null;
    orders?: {
        revenue: string;
        latest: { id: number; customer: string; status: string; total: string; url: string }[];
    } | null;
    online_users?: { id: number; name: string; photo_url: string | null; last_seen_at: string | null }[] | null;
    new_in_period?: { records: number; pages: number; messages: number; users: number };
}>();

const number = new Intl.NumberFormat();
const range = ref<{ start: string; end: string } | null>({ ...props.period });
const today = todayValue().toString();
const loadingPeriod = ref(false);

usePoll(30_000, { only: ['stats', 'online_users', 'health'] });

watch(range, (value) => {
    if (!value || (value.start === props.period.start && value.end === props.period.end)) {
        return;
    }
    router.get(
        '/admin',
        { start: value.start, end: value.end },
        {
            preserveState: true,
            preserveScroll: true,
            replace: true,
            only: ['new_in_period', 'period'],
            onStart: () => (loadingPeriod.value = true),
            onFinish: () => (loadingPeriod.value = false),
        },
    );
});

const activityRows = computed(() =>
    props.shows.activity_log ? (props.activity as ActivityRow[] | undefined) : undefined,
);
const editRows = computed(() => (props.shows.activity_log ? undefined : (props.activity as Edit[] | undefined)));

const scheduler = computed(() => {
    if (!props.health?.scheduler_last_ran) {
        return 'It has never run.';
    }

    return `It last ran ${relativeTime(props.health.scheduler_last_ran)}.`;
});

const statColumns = computed(() => (props.shows.unread ? 'xl:grid-cols-4' : 'xl:grid-cols-3'));
const sideCards = computed(
    () =>
        [props.shows.messages, props.shows.bookings, props.shows.orders, props.shows.online_users].filter(Boolean)
            .length,
);

function dismissFailedJobs() {
    router.post('/admin/dashboard/dismiss-failed-jobs', {}, { preserveScroll: true, only: ['health'] });
}

function plural(count: number, one: string, many: string): string {
    return (count === 1 ? one : many).replace(':count', number.format(count));
}
</script>

<template>
    <AdminLayout title="Dashboard">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem>Dashboard</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <div class="grid gap-6 md:gap-8">
            <Callout
                v-if="mail_missing"
                variant="warning"
                icon="exclamation-triangle"
                inline
                heading="No email provider is set up"
                data-mail-warning
            >
                Nothing your site sends will reach anyone. Invitations, contact form notifications and password resets
                are written to a log file instead.
                <template #actions>
                    <Button size="sm" href="/admin/settings/integrations">Set up email</Button>
                </template>
            </Callout>

            <Callout
                v-if="update_available"
                icon="arrow-down-tray"
                inline
                :heading="`Update available: ${update_available}`"
                data-update-available
            >
                <template #actions>
                    <Button size="sm" href="/admin/settings/updates">Review and update</Button>
                </template>
            </Callout>

            <Deferred v-if="shows.health" data="health">
                <template #fallback />
                <div v-if="health" class="grid gap-4 empty:hidden">
                    <Callout
                        v-if="health.shows_warnings && !health.scheduler_running"
                        variant="warning"
                        icon="clock"
                        heading="The scheduler isn’t running"
                        data-scheduler-warning
                    >
                        Backups, update checks and releasing stock from abandoned checkouts need a cron entry that runs
                        wireup schedule:run every minute. {{ scheduler }}
                    </Callout>
                    <Callout
                        v-if="health.shows_warnings && health.waiting_jobs > 0"
                        variant="warning"
                        icon="inbox-stack"
                        :heading="
                            plural(
                                health.waiting_jobs,
                                ':count email or webhook is waiting',
                                ':count emails and webhooks are waiting',
                            )
                        "
                        data-waiting-jobs
                    >
                        They have waited over 15 minutes. Start a queue worker with wireup queue:work.
                    </Callout>
                    <Callout
                        v-if="health.failed_jobs > 0"
                        variant="danger"
                        icon="exclamation-triangle"
                        inline
                        :heading="
                            plural(
                                health.failed_jobs,
                                ':count background task failed this week',
                                ':count background tasks failed this week',
                            )
                        "
                        data-failed-jobs
                    >
                        <template #actions>
                            <Button v-if="can_dismiss" size="sm" variant="ghost" @click="dismissFailedJobs"
                                >Dismiss</Button
                            >
                            <Button size="sm" href="/admin/settings/errors">See errors</Button>
                        </template>
                    </Callout>
                </div>
            </Deferred>

            <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                <div>
                    <Heading size="xl" :level="1">Welcome back, {{ name }}</Heading>
                    <Subheading>Here's what's happening across your site.</Subheading>
                </div>
                <div class="w-full sm:w-64">
                    <DatePicker
                        v-model="range"
                        mode="range"
                        :max="today"
                        presets="today yesterday thisWeek last7Days thisMonth last30Days last3Months last6Months yearToDate allTime"
                    />
                </div>
            </div>

            <div :class="['grid gap-4 sm:grid-cols-2', statColumns]" data-stats>
                <Deferred data="stats">
                    <template #fallback>
                        <Card v-for="index in shows.unread ? 4 : 3" :key="index" class="flex items-center gap-4">
                            <Skeleton class="size-12 shrink-0 rounded-xl" />
                            <div class="grid flex-1 gap-2">
                                <Skeleton class="h-6 w-16" />
                                <Skeleton class="h-4 w-28" />
                            </div>
                        </Card>
                    </template>
                    <template v-if="stats">
                        <Card class="flex items-center gap-4">
                            <div
                                class="flex size-12 shrink-0 items-center justify-center rounded-xl bg-sky-500/10 text-sky-600 dark:text-sky-400"
                            >
                                <Icon name="document-check" class="size-6" />
                            </div>
                            <div class="min-w-0">
                                <Heading size="xl" class="tabular-nums">{{ number.format(stats.published) }}</Heading>
                                <Subheading>Published items</Subheading>
                            </div>
                        </Card>
                        <InertiaLink v-if="stats.unread !== null" href="/admin/inbox" prefetch class="block">
                            <Card class="flex h-full items-center gap-4 transition hover:shadow-md">
                                <div
                                    class="flex size-12 shrink-0 items-center justify-center rounded-xl bg-amber-500/10 text-amber-600 dark:text-amber-400"
                                >
                                    <Icon name="envelope" class="size-6" />
                                </div>
                                <div class="min-w-0">
                                    <Heading size="xl" class="tabular-nums">{{ number.format(stats.unread) }}</Heading>
                                    <Subheading>Unread messages</Subheading>
                                </div>
                            </Card>
                        </InertiaLink>
                        <Card class="flex items-center gap-4">
                            <div
                                class="flex size-12 shrink-0 items-center justify-center rounded-xl bg-violet-500/10 text-violet-600 dark:text-violet-400"
                            >
                                <Icon name="photo" class="size-6" />
                            </div>
                            <div class="min-w-0">
                                <Heading size="xl" class="tabular-nums">{{ stats.media_size }}</Heading>
                                <Subheading>{{ plural(stats.media_count, ':count file', ':count files') }}</Subheading>
                            </div>
                        </Card>
                        <Card class="flex items-center gap-4">
                            <div
                                class="relative flex size-12 shrink-0 items-center justify-center rounded-xl bg-emerald-500/10 text-emerald-600 dark:text-emerald-400"
                            >
                                <Icon name="users" class="size-6" />
                                <span
                                    v-if="stats.online > 0"
                                    class="absolute top-2 right-2 size-2 animate-pulse rounded-full bg-emerald-500"
                                />
                            </div>
                            <div class="min-w-0">
                                <Heading size="xl" class="tabular-nums" data-online>{{
                                    number.format(stats.online)
                                }}</Heading>
                                <Subheading>Online now</Subheading>
                            </div>
                        </Card>
                    </template>
                </Deferred>
            </div>

            <div class="grid items-start gap-6 lg:grid-cols-3">
                <div class="grid gap-6 lg:col-span-2">
                    <Card class="grid gap-4">
                        <Heading size="lg">Content</Heading>
                        <Deferred data="content">
                            <template #fallback>
                                <div class="grid gap-3 sm:grid-cols-2">
                                    <Skeleton v-for="index in 2" :key="index" class="h-16 rounded-xl" />
                                </div>
                            </template>
                            <div class="grid gap-3 sm:grid-cols-2">
                                <InertiaLink
                                    v-for="stat in content"
                                    :key="stat.key"
                                    :href="stat.url"
                                    prefetch
                                    class="flex items-center gap-3 rounded-xl border border-zinc-200 p-3 transition hover:bg-zinc-50 dark:border-white/10 dark:hover:bg-white/5"
                                    data-content-stat
                                >
                                    <Icon :name="stat.icon" class="size-5 shrink-0 text-zinc-400" />
                                    <div class="min-w-0 flex-1">
                                        <Heading class="truncate">{{ stat.name }}</Heading>
                                        <Text size="sm" variant="subtle">
                                            <template v-if="stat.published !== null"
                                                >{{ number.format(stat.published) }} live · </template
                                            >{{ number.format(stat.total) }} total
                                        </Text>
                                    </div>
                                </InertiaLink>
                            </div>
                        </Deferred>
                    </Card>

                    <Card class="grid gap-4" data-recent-activity>
                        <div class="flex items-center justify-between">
                            <Heading size="lg">Recent activity</Heading>
                            <Button v-if="shows.activity_log" size="sm" variant="ghost" href="/admin/settings/activity"
                                >View all</Button
                            >
                        </div>
                        <Deferred data="activity">
                            <template #fallback>
                                <div class="grid gap-4">
                                    <div v-for="index in 5" :key="index" class="grid gap-2">
                                        <Skeleton class="h-4 w-1/2" />
                                        <Skeleton class="h-3 w-1/3" />
                                    </div>
                                </div>
                            </template>
                            <template v-if="activityRows">
                                <Text v-if="activityRows.length === 0" variant="subtle">Nothing yet.</Text>
                                <div v-else class="divide-y divide-zinc-100 dark:divide-white/5">
                                    <div
                                        v-for="row in activityRows"
                                        :key="row.id"
                                        class="flex items-center gap-3 py-2.5 first:pt-0 last:pb-0"
                                    >
                                        <Icon
                                            :name="row.icon ?? 'clock'"
                                            variant="mini"
                                            class="shrink-0 text-zinc-400"
                                        />
                                        <div class="min-w-0 flex-1">
                                            <Heading class="truncate">
                                                <InertiaLink
                                                    v-if="row.subject_url"
                                                    :href="row.subject_url"
                                                    prefetch
                                                    class="hover:underline"
                                                    >{{ row.subject }}</InertiaLink
                                                >
                                                <template v-else>{{ row.subject ?? row.label }}</template>
                                            </Heading>
                                            <Text size="sm" variant="subtle" class="truncate">
                                                {{
                                                    [
                                                        row.subject ? row.label : null,
                                                        row.actor,
                                                        relativeTime(row.created_at),
                                                    ]
                                                        .filter(Boolean)
                                                        .join(' · ')
                                                }}
                                            </Text>
                                        </div>
                                    </div>
                                </div>
                            </template>
                            <template v-else-if="editRows">
                                <Text v-if="editRows.length === 0" variant="subtle">Nothing edited yet.</Text>
                                <div v-else class="divide-y divide-zinc-100 dark:divide-white/5">
                                    <InertiaLink
                                        v-for="item in editRows"
                                        :key="item.url"
                                        :href="item.url"
                                        prefetch
                                        class="flex items-center gap-3 py-2.5 first:pt-0 last:pb-0"
                                    >
                                        <div class="min-w-0 flex-1">
                                            <Heading class="truncate">{{ item.title }}</Heading>
                                            <Text size="sm" variant="subtle">
                                                {{ item.type }} · {{ relativeTime(item.updated_at)
                                                }}<template v-if="item.editor"> · by {{ item.editor }}</template>
                                            </Text>
                                        </div>
                                        <StatusBadge :color="item.status.color">{{ item.status.label }}</StatusBadge>
                                    </InertiaLink>
                                </div>
                            </template>
                        </Deferred>
                    </Card>
                </div>

                <div class="grid gap-6">
                    <Deferred v-if="sideCards > 0" :data="['messages', 'bookings', 'orders', 'online_users']">
                        <template #fallback>
                            <Card v-for="index in sideCards" :key="index" class="grid gap-4">
                                <Skeleton class="h-5 w-32" />
                                <div class="grid gap-3">
                                    <Skeleton v-for="row in 3" :key="row" class="h-4" />
                                </div>
                            </Card>
                        </template>

                        <Card v-if="messages" class="grid gap-4" data-latest-messages>
                            <div class="flex items-center justify-between">
                                <Heading size="lg">Latest messages</Heading>
                                <Button size="sm" variant="ghost" href="/admin/inbox">View all</Button>
                            </div>
                            <Text v-if="messages.length === 0" variant="subtle">No messages yet.</Text>
                            <div v-else class="divide-y divide-zinc-100 dark:divide-white/5">
                                <InertiaLink
                                    v-for="message in messages"
                                    :key="message.id"
                                    :href="message.url"
                                    prefetch
                                    class="flex items-start gap-3 py-2.5 first:pt-0 last:pb-0"
                                >
                                    <div class="min-w-0 flex-1">
                                        <div class="flex items-center gap-1">
                                            <Heading class="truncate">{{ message.sender }}</Heading>
                                            <span
                                                v-if="message.unread"
                                                class="size-2 shrink-0 animate-pulse rounded-full bg-sky-500"
                                            />
                                        </div>
                                        <Text size="sm" class="truncate">{{ message.summary }}</Text>
                                    </div>
                                    <Text size="sm" variant="subtle" class="shrink-0">{{
                                        relativeTime(message.created_at)
                                    }}</Text>
                                </InertiaLink>
                            </div>
                        </Card>

                        <Card v-if="bookings" class="grid gap-4" data-upcoming-bookings>
                            <div class="flex items-center justify-between">
                                <Heading size="lg">Upcoming bookings</Heading>
                                <Button size="sm" variant="ghost" href="/admin/bookings">View all</Button>
                            </div>
                            <Text v-if="bookings.length === 0" variant="subtle">No upcoming bookings.</Text>
                            <div v-else class="divide-y divide-zinc-100 dark:divide-white/5">
                                <InertiaLink
                                    v-for="booking in bookings"
                                    :key="booking.id"
                                    :href="booking.url"
                                    prefetch
                                    class="flex items-center gap-3 py-2.5 first:pt-0 last:pb-0"
                                >
                                    <div class="min-w-0 flex-1">
                                        <Heading class="truncate">{{ booking.label }}</Heading>
                                        <Text size="sm" class="truncate">{{ booking.service }}</Text>
                                    </div>
                                    <Text size="sm" class="shrink-0 tabular-nums">{{ booking.when }}</Text>
                                </InertiaLink>
                            </div>
                        </Card>

                        <Card v-if="orders" class="grid gap-4" data-latest-orders>
                            <div class="flex items-center justify-between">
                                <div>
                                    <Heading size="lg">Latest orders</Heading>
                                    <Text size="sm">{{ orders.revenue }} this month</Text>
                                </div>
                                <Button size="sm" variant="ghost" href="/admin/orders">View all</Button>
                            </div>
                            <Text v-if="orders.latest.length === 0" variant="subtle">No orders yet.</Text>
                            <div v-else class="divide-y divide-zinc-100 dark:divide-white/5">
                                <InertiaLink
                                    v-for="order in orders.latest"
                                    :key="order.id"
                                    :href="order.url"
                                    prefetch
                                    class="flex items-center gap-3 py-2.5 first:pt-0 last:pb-0"
                                >
                                    <div class="min-w-0 flex-1">
                                        <Heading class="truncate">{{ order.customer }}</Heading>
                                        <Text size="sm">{{ order.status }}</Text>
                                    </div>
                                    <Text size="sm" class="shrink-0 tabular-nums">{{ order.total }}</Text>
                                </InertiaLink>
                            </div>
                        </Card>

                        <Card v-if="online_users" class="grid gap-4" data-online-users>
                            <Heading size="lg">Users online</Heading>
                            <Text v-if="online_users.length === 0" variant="subtle">No one else is online.</Text>
                            <TransitionGroup v-else tag="div" name="list" class="flex flex-col gap-3">
                                <div v-for="user in online_users" :key="user.id" class="flex items-center gap-3">
                                    <Avatar size="sm" :name="user.name" :src="user.photo_url" />
                                    <div class="min-w-0 flex-1">
                                        <Heading class="truncate">{{ user.name }}</Heading>
                                        <Text v-if="user.last_seen_at" size="sm" variant="subtle">{{
                                            relativeTime(user.last_seen_at)
                                        }}</Text>
                                    </div>
                                </div>
                            </TransitionGroup>
                        </Card>
                    </Deferred>

                    <Card class="grid gap-4" data-new-in-period>
                        <Heading size="lg">New this period</Heading>
                        <Deferred data="new_in_period">
                            <template #fallback>
                                <div class="grid grid-cols-2 gap-3">
                                    <Skeleton v-for="index in 4" :key="index" class="h-12" />
                                </div>
                            </template>
                            <div
                                v-if="new_in_period"
                                :class="['grid grid-cols-2 gap-3 transition-opacity', loadingPeriod && 'opacity-50']"
                            >
                                <div>
                                    <Heading size="lg" class="tabular-nums">{{
                                        number.format(new_in_period.records)
                                    }}</Heading>
                                    <Subheading>Records</Subheading>
                                </div>
                                <div>
                                    <Heading size="lg" class="tabular-nums">{{
                                        number.format(new_in_period.pages)
                                    }}</Heading>
                                    <Subheading>Pages</Subheading>
                                </div>
                                <div v-if="shows.messages_count">
                                    <Heading size="lg" class="tabular-nums">{{
                                        number.format(new_in_period.messages)
                                    }}</Heading>
                                    <Subheading>Messages</Subheading>
                                </div>
                                <div>
                                    <Heading size="lg" class="tabular-nums">{{
                                        number.format(new_in_period.users)
                                    }}</Heading>
                                    <Subheading>Users</Subheading>
                                </div>
                            </div>
                        </Deferred>
                    </Card>
                </div>
            </div>
        </div>
    </AdminLayout>
</template>

<style scoped>
.list-enter-active,
.list-leave-active {
    transition: all 0.3s ease;
}

.list-enter-from,
.list-leave-to {
    opacity: 0;
    transform: translateY(-4px);
}
</style>
