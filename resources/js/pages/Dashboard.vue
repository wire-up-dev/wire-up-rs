<script setup lang="ts">
import { Deferred, Link as InertiaLink, router, usePoll } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';
import Skeleton from '@/components/admin/Skeleton.vue';
import StatCard from '@/components/admin/StatCard.vue';
import StatusBadge from '@/components/admin/StatusBadge.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { openMediaGallery } from '@/lib/media';
import { relativeTime } from '@/lib/time';
import {
    Avatar,
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Callout,
    Card,
    Heading,
    Icon,
    Subheading,
    Text,
} from '@/components/ui';
import type { IconName } from '@/components/ui/icons';

interface TrendPoint {
    date: string;
    value: number;
}

interface Health {
    shows_warnings: boolean;
    scheduler_running: boolean;
    scheduler_last_ran: string | null;
    waiting_jobs: number;
    failed_jobs: number;
    configuration_problems: string[];
}

interface ActivityRow {
    id: number;
    label: string;
    icon: IconName | null;
    actor: string;
    subject: string | null;
    subject_url: string | null;
    created_at: string;
    times: number;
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
    contact_missing: boolean;
    update_available: string | null;
    can_dismiss: boolean;
    shows: {
        unread: boolean;
        activity_log: boolean;
        messages: boolean;
        messages_count: boolean;
        bookings: boolean;
        orders: boolean;
        online_users: boolean;
    };
    health: Health | null;
    tasks_stopped: 'schedule' | 'queue' | null;
    can_pages: boolean;
    stats?: {
        published: number;
        unread: number | null;
        to_ship: number | null;
        media: { count: number; size: string } | null;
        online: number;
        trends: Record<'published' | 'online', TrendPoint[]> &
            Record<'unread' | 'orders' | 'media', TrendPoint[] | null>;
    };
    content?: { key: string; name: string; icon: IconName; total: number; published: number; url: string }[];
    activity?: ActivityRow[] | Edit[];
    messages?:
        | { id: number; sender: string; summary: string; unread: boolean; created_at: string; url: string }[]
        | null;
    bookings?: { id: number; label: string; service: string; when: string; url: string }[] | null;
    orders?: {
        revenue: string;
        latest: {
            id: number;
            customer: string;
            status: { label: string; color: string };
            total: string;
            url: string;
        }[];
    } | null;
    online_users?: { id: number; name: string; photo_url: string | null; last_seen_at: string | null }[] | null;
}>();

const number = new Intl.NumberFormat('en-US');
usePoll(30_000, { only: ['stats', 'online_users', 'health', 'tasks_stopped'] });

const activityRows = computed(() =>
    props.shows.activity_log ? (props.activity as ActivityRow[] | undefined) : undefined,
);
function happened(row: ActivityRow): string {
    return row.times > 1 ? `${row.label} ${row.times} times` : row.label;
}

const editRows = computed(() => (props.shows.activity_log ? undefined : (props.activity as Edit[] | undefined)));

const hasWarnings = computed(() => {
    const health = props.health;

    return (
        health !== null &&
        (health.configuration_problems.length > 0 ||
            health.failed_jobs > 0 ||
            (health.shows_warnings && (!health.scheduler_running || health.waiting_jobs > 0)))
    );
});

const scheduler = computed(() => {
    if (!props.health?.scheduler_last_ran) {
        return 'It has never run.';
    }

    return `It last ran ${relativeTime(props.health.scheduler_last_ran)}.`;
});

const statColumns = computed(() => (props.shows.unread ? 'xl:grid-cols-4' : 'xl:grid-cols-3'));
const statLabels = computed(() => [
    'Published pages',
    ...(props.shows.unread ? ['Unread messages'] : []),
    props.shows.orders ? 'Orders to ship' : 'Media files',
    'People on the site now',
]);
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

        <div class="grid grid-cols-1 gap-6 md:gap-8">
            <div>
                <Heading size="xl" :level="2">Welcome back, {{ name }}</Heading>
            </div>

            <div :class="['grid grid-cols-2 gap-3 sm:gap-4', statColumns]" data-stats>
                <Deferred data="stats">
                    <template #fallback>
                        <Card
                            v-for="label in statLabels"
                            :key="label"
                            class="flex flex-col gap-2 p-4 pb-10 max-xl:last:odd:col-span-2 sm:flex-row sm:items-center sm:gap-4 sm:p-6 sm:pb-11"
                        >
                            <Skeleton class="size-9 shrink-0 rounded-xl sm:size-12" />
                            <div class="min-w-0">
                                <Skeleton class="mb-1 h-7 w-16" />
                                <Skeleton class="text-sm text-transparent select-none">{{ label }}</Skeleton>
                            </div>
                        </Card>
                    </template>
                    <template v-if="stats">
                        <StatCard
                            icon="document-check"
                            tone="sky"
                            :value="stats.published"
                            label="Published pages"
                            trend="Published"
                            :points="stats.trends.published"
                            :href="can_pages ? '/admin/pages?status=published' : undefined"
                        />
                        <StatCard
                            v-if="stats.unread !== null"
                            icon="envelope"
                            tone="amber"
                            :value="stats.unread"
                            label="Unread messages"
                            trend="Messages received"
                            :points="stats.trends.unread ?? []"
                            href="/admin/inbox"
                        />
                        <StatCard
                            v-if="stats.to_ship !== null"
                            icon="shopping-bag"
                            tone="violet"
                            :value="stats.to_ship"
                            :label="plural(stats.to_ship, 'Order to ship', 'Orders to ship')"
                            trend="Paid orders"
                            :points="stats.trends.orders ?? []"
                            href="/admin/orders?status=to_ship"
                        />
                        <StatCard
                            v-else-if="stats.media"
                            icon="photo"
                            tone="violet"
                            :value="stats.media.size"
                            :label="plural(stats.media.count, ':count file', ':count files')"
                            trend="Uploads"
                            :points="stats.trends.media ?? []"
                            clickable
                            @click="openMediaGallery()"
                        />
                        <StatCard
                            icon="users"
                            tone="emerald"
                            :value="stats.online"
                            label="People on the site now"
                            trend="Page views"
                            :points="stats.trends.online"
                            href="/admin/analytics"
                            data-online
                        >
                            <template v-if="stats.online > 0" #icon>
                                <span class="absolute -top-0.5 -right-0.5 flex size-2 sm:top-2 sm:right-2">
                                    <span
                                        class="absolute inline-flex size-full animate-ping rounded-full bg-emerald-400 opacity-75 motion-reduce:hidden"
                                    />
                                    <span class="relative inline-flex size-2 rounded-full bg-emerald-500" />
                                </span>
                            </template>
                        </StatCard>
                    </template>
                </Deferred>
            </div>

            <Callout
                v-if="mail_missing"
                variant="warning"
                color="orange"
                icon="exclamation-triangle"
                heading="No email provider is set up"
                data-mail-warning
            >
                Nothing your site sends will reach anyone. Invitations, contact form notifications and password resets
                are written to a log file instead.
                <template #actions>
                    <Button href="/admin/settings/integrations?connect=mail">Set up email</Button>
                </template>
            </Callout>

            <Callout
                v-if="contact_missing"
                variant="warning"
                color="orange"
                icon="exclamation-triangle"
                heading="No communication email is set"
                data-contact-warning
            >
                New form messages, orders and bookings are saved, but you don’t get an email about them.
                <template #actions>
                    <Button href="/admin/settings/general">Add an email</Button>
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

            <Callout
                v-if="tasks_stopped"
                variant="warning"
                icon="clock"
                :heading="
                    tasks_stopped === 'schedule'
                        ? 'Backups and updates are not running'
                        : 'Emails are waiting to be sent'
                "
                data-tasks-stopped
            >
                Ask your developer to look at it.
            </Callout>

            <div v-if="health && hasWarnings" class="grid grid-cols-1 gap-4">
                <Callout
                    v-if="health.configuration_problems.length > 0"
                    variant="danger"
                    icon="exclamation-triangle"
                    heading="Updates and background tasks can’t run"
                    data-configuration-problems
                >
                    <p v-for="problem in health.configuration_problems" :key="problem">{{ problem }}</p>
                </Callout>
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
                        <Button v-if="can_dismiss" size="sm" variant="ghost" @click="dismissFailedJobs">Dismiss</Button>
                        <Button size="sm" href="/admin/settings/errors">See errors</Button>
                    </template>
                </Callout>
            </div>

            <div class="grid grid-cols-1 items-start gap-6 lg:grid-cols-3">
                <div class="grid grid-cols-1 gap-6 lg:col-span-2">
                    <Card class="grid grid-cols-1 gap-4">
                        <Heading size="lg" :level="2">Content</Heading>
                        <Deferred data="content">
                            <template #fallback>
                                <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
                                    <Skeleton v-for="index in 2" :key="index" class="h-16 rounded-xl" />
                                </div>
                            </template>
                            <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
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
                                            {{ number.format(stat.published) }} live ·
                                            {{ number.format(stat.total) }} total
                                        </Text>
                                    </div>
                                </InertiaLink>
                            </div>
                        </Deferred>
                    </Card>

                    <Card class="grid grid-cols-1 gap-4" data-recent-activity>
                        <div class="flex items-center justify-between">
                            <Heading size="lg" :level="2">Recent activity</Heading>
                            <Button v-if="shows.activity_log" size="sm" variant="ghost" href="/admin/settings/activity"
                                >View all</Button
                            >
                        </div>
                        <Deferred data="activity">
                            <template #fallback>
                                <div class="grid grid-cols-1 gap-4">
                                    <div v-for="index in 5" :key="index" class="grid grid-cols-1 gap-2">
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
                                        class="relative flex items-center gap-3 py-2.5 first:pt-0 last:pb-0"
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
                                                    class="after:absolute after:inset-0 after:rounded-sm hover:underline focus-visible:outline-none focus-visible:after:outline-default pointer-coarse:after:-inset-y-1"
                                                    >{{ row.subject }}</InertiaLink
                                                >
                                                <template v-else>{{ row.subject ?? happened(row) }}</template>
                                            </Heading>
                                            <Text size="sm" variant="subtle" class="truncate">
                                                {{
                                                    [
                                                        row.subject ? happened(row) : null,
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
                                        class="relative flex touch-target-y items-center gap-3 py-2.5 first:pt-0 last:pb-0"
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

                <div class="grid grid-cols-1 gap-6 max-lg:order-first">
                    <Deferred v-if="sideCards > 0" :data="['messages', 'bookings', 'orders', 'online_users']">
                        <template #fallback>
                            <Card v-for="index in sideCards" :key="index" class="grid grid-cols-1 gap-4">
                                <Skeleton class="h-5 w-32" />
                                <div class="grid grid-cols-1 gap-3">
                                    <Skeleton v-for="row in 3" :key="row" class="h-4" />
                                </div>
                            </Card>
                        </template>

                        <Card v-if="messages" class="grid grid-cols-1 gap-4" data-latest-messages>
                            <div class="flex items-center justify-between">
                                <Heading size="lg" :level="2">Latest messages</Heading>
                                <Button size="sm" variant="ghost" href="/admin/inbox">View all</Button>
                            </div>
                            <Text v-if="messages.length === 0" variant="subtle">No messages yet.</Text>
                            <div v-else class="divide-y divide-zinc-100 dark:divide-white/5">
                                <InertiaLink
                                    v-for="message in messages"
                                    :key="message.id"
                                    :href="message.url"
                                    prefetch
                                    class="relative flex touch-target-y items-start gap-3 py-2.5 first:pt-0 last:pb-0"
                                >
                                    <div class="min-w-0 flex-1">
                                        <div class="flex items-center gap-1">
                                            <Heading class="truncate">{{ message.sender }}</Heading>
                                            <span
                                                v-if="message.unread"
                                                class="size-2 shrink-0 rounded-full bg-sky-500"
                                                role="img"
                                                aria-label="Unread"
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

                        <Card v-if="bookings" class="grid grid-cols-1 gap-4" data-upcoming-bookings>
                            <div class="flex items-center justify-between">
                                <Heading size="lg" :level="2">Upcoming bookings</Heading>
                                <Button size="sm" variant="ghost" href="/admin/bookings">View all</Button>
                            </div>
                            <Text v-if="bookings.length === 0" variant="subtle">No upcoming bookings.</Text>
                            <div v-else class="divide-y divide-zinc-100 dark:divide-white/5">
                                <InertiaLink
                                    v-for="booking in bookings"
                                    :key="booking.id"
                                    :href="booking.url"
                                    prefetch
                                    class="relative flex touch-target-y items-center gap-3 py-2.5 first:pt-0 last:pb-0"
                                >
                                    <div class="min-w-0 flex-1">
                                        <Heading class="truncate">{{ booking.label }}</Heading>
                                        <Text size="sm" class="tabular-nums">{{ booking.when }}</Text>
                                        <Text size="sm" class="truncate">{{ booking.service }}</Text>
                                    </div>
                                </InertiaLink>
                            </div>
                        </Card>

                        <Card v-if="orders" class="grid grid-cols-1 gap-4" data-latest-orders>
                            <div class="flex items-center justify-between">
                                <div>
                                    <Heading size="lg" :level="2">Latest orders</Heading>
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
                                    class="relative flex touch-target-y items-center gap-3 py-2.5 first:pt-0 last:pb-0"
                                >
                                    <div class="min-w-0 flex-1">
                                        <Heading class="truncate">{{ order.customer }}</Heading>
                                        <StatusBadge :color="order.status.color" class="mt-1">{{
                                            order.status.label
                                        }}</StatusBadge>
                                    </div>
                                    <Text size="sm" class="shrink-0 tabular-nums">{{ order.total }}</Text>
                                </InertiaLink>
                            </div>
                        </Card>

                        <Card v-if="online_users" class="grid grid-cols-1 gap-4" data-online-users>
                            <div class="flex items-center gap-2">
                                <Heading size="lg" :level="2">Users online</Heading>
                                <span class="relative flex size-2" aria-hidden="true">
                                    <span
                                        class="absolute inline-flex size-full animate-ping rounded-full bg-emerald-400 opacity-75 motion-reduce:hidden"
                                    />
                                    <span class="relative inline-flex size-2 rounded-full bg-emerald-500" />
                                </span>
                            </div>
                            <Text v-if="online_users.length === 0" variant="subtle">No one else is online.</Text>
                            <TransitionGroup v-else tag="div" name="list" class="flex flex-col gap-3">
                                <div v-for="user in online_users" :key="user.id" class="flex items-center gap-3">
                                    <div class="relative shrink-0">
                                        <Avatar size="sm" :name="user.name" :src="user.photo_url" />
                                        <span
                                            class="absolute -right-0.5 -bottom-0.5 size-2.5 rounded-full bg-emerald-500 ring-2 ring-white dark:ring-zinc-700"
                                        />
                                    </div>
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
