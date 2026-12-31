<script setup lang="ts">
import { Deferred, router } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';
import Skeleton from '@/components/admin/Skeleton.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import {
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Callout,
    Card,
    Chart,
    CountUp,
    DatePicker,
    Heading,
    Icon,
    Subheading,
    Text,
} from '@/components/ui';
import { todayValue } from '@/components/ui/date';
import type { IconName } from '@/components/ui/icons';

type Totals = { active_users: number; new_users: number; sessions: number; page_views: number };
type Point = { date: string; value: number };
type Ranked = { name: string; count: number }[];
type Activity = {
    bookings?: { total: number; cancelled: number; series: Point[]; by_service: Ranked };
    orders?: { total: number; revenue: string; series: Point[] };
    members?: { total: number; series: Point[] };
};
type Metric = 'bookings' | 'orders' | 'members';
type Visitors = {
    views: number;
    series: Point[];
    pages: { title: string | null; path: string; views: number }[];
    elements: { path: string; name: string; impressions: number; hovers: number; clicks: number }[];
};

const props = defineProps<{
    period: { start: string; end: string };
    google: boolean;
    can_connect: boolean;
    activity?: Activity;
    visitors?: Visitors;
    totals?: Totals | null;
    timeseries?: { date: string; users: number }[] | null;
    countries?: { country: string; users: number }[] | null;
    pages?: { path: string; title: string; views: number }[] | null;
}>();

const number = new Intl.NumberFormat('en-US');
const today = todayValue().toString();
const range = ref<{ start: string; end: string } | null>({ ...props.period });
const loading = ref(false);

const unavailable = computed(
    () =>
        props.google &&
        (props.totals === null || props.timeseries === null || props.countries === null || props.pages === null),
);

const cards = computed<{ key: keyof Totals; label: string; icon: IconName; tone: string }[]>(() => [
    { key: 'active_users', label: 'Active users', icon: 'users', tone: 'bg-sky-500/10 text-sky-600 dark:text-sky-400' },
    {
        key: 'new_users',
        label: 'New users',
        icon: 'user-plus',
        tone: 'bg-emerald-500/10 text-emerald-600 dark:text-emerald-400',
    },
    {
        key: 'sessions',
        label: 'Sessions',
        icon: 'cursor-arrow-rays',
        tone: 'bg-violet-500/10 text-violet-600 dark:text-violet-400',
    },
    { key: 'page_views', label: 'Page views', icon: 'eye', tone: 'bg-amber-500/10 text-amber-600 dark:text-amber-400' },
]);

const metrics = computed(() => {
    const activity = props.activity ?? {};
    const list: {
        key: Metric;
        label: string;
        value: string;
        detail?: string;
        icon: IconName;
        tone: string;
        series: Point[];
    }[] = [];

    if (activity.bookings) {
        list.push({
            key: 'bookings',
            label: 'Bookings',
            value: number.format(activity.bookings.total),
            detail: activity.bookings.cancelled ? `${number.format(activity.bookings.cancelled)} cancelled` : undefined,
            icon: 'calendar-days',
            tone: 'bg-violet-500/10 text-violet-600 dark:text-violet-400',
            series: activity.bookings.series,
        });
    }
    if (activity.orders) {
        list.push({
            key: 'orders',
            label: 'Revenue',
            value: activity.orders.revenue,
            detail: `${number.format(activity.orders.total)} ${activity.orders.total === 1 ? 'order' : 'orders'}`,
            icon: 'banknotes',
            tone: 'bg-emerald-500/10 text-emerald-600 dark:text-emerald-400',
            series: activity.orders.series,
        });
    }
    if (activity.members) {
        list.push({
            key: 'members',
            label: 'New members',
            value: number.format(activity.members.total),
            icon: 'user-plus',
            tone: 'bg-amber-500/10 text-amber-600 dark:text-amber-400',
            series: activity.members.series,
        });
    }

    return list;
});

const chosen = ref<Metric | null>(null);
const metric = computed(() => metrics.value.find((item) => item.key === chosen.value) ?? metrics.value[0]);
const chartTones: Record<Metric, string> = {
    bookings: 'text-violet-500',
    orders: 'text-emerald-500',
    members: 'text-amber-500',
};
const label = (name: string): string => {
    const words = name.replace(/[-_]+/g, ' ').trim();

    return words.charAt(0).toUpperCase() + words.slice(1);
};

const clickRate = (clicks: number, impressions: number): string =>
    impressions > 0 ? `${Math.round((clicks / impressions) * 100)}%` : '—';

watch(range, (value) => {
    if (!value || (value.start === props.period.start && value.end === props.period.end)) {
        return;
    }
    router.get(
        '/admin/analytics',
        { start: value.start, end: value.end },
        {
            preserveState: true,
            preserveScroll: true,
            replace: true,
            only: ['period', 'activity', 'visitors', 'totals', 'timeseries', 'countries', 'pages'],
            onStart: () => (loading.value = true),
            onFinish: () => (loading.value = false),
        },
    );
});
</script>

<template>
    <AdminLayout title="Analytics">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem>Analytics</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <div class="space-y-6 md:space-y-8">
            <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                <div>
                    <Heading size="xl" :level="2">Analytics</Heading>
                    <Subheading>Visitors and site activity.</Subheading>
                </div>
                <div class="flex w-full items-center gap-3 sm:w-auto">
                    <Icon v-if="loading" name="arrow-path" class="size-5 shrink-0 animate-spin text-zinc-400" />
                    <div class="w-full sm:w-64">
                        <DatePicker
                            v-model="range"
                            aria-label="Dates"
                            mode="range"
                            :max="today"
                            presets="today yesterday thisWeek last7Days thisMonth last30Days last3Months last6Months yearToDate"
                        />
                    </div>
                </div>
            </div>

            <Callout
                v-if="unavailable"
                variant="warning"
                icon="exclamation-triangle"
                heading="Analytics unavailable"
                data-analytics-unavailable
            >
                Google Analytics did not respond. Check the connection in Settings → Integrations.
                <template #actions>
                    <Button size="sm" href="/admin/settings/integrations?connect=google-analytics"
                        >Open integrations</Button
                    >
                </template>
            </Callout>

            <Callout
                v-if="can_connect"
                color="blue"
                icon="chart-bar"
                inline
                heading="Get more detail from Google Analytics"
                data-analytics-connect
            >
                Add visitors, new users, sessions, top countries and page titles to this page.
                <template #actions>
                    <Button href="/admin/settings/integrations?connect=google-analytics" icon-trailing="arrow-right"
                        >Connect Google</Button
                    >
                </template>
            </Callout>

            <template v-if="google && !unavailable">
                <div class="grid gap-4 sm:grid-cols-2 xl:grid-cols-4" data-totals>
                    <Deferred data="totals">
                        <template #fallback>
                            <Card v-for="index in 4" :key="index" class="flex items-center gap-4">
                                <Skeleton class="size-12 shrink-0 rounded-xl" />
                                <div class="grid flex-1 gap-2">
                                    <Skeleton class="h-6 w-16" />
                                    <Skeleton class="h-4 w-28" />
                                </div>
                            </Card>
                        </template>
                        <template v-if="totals">
                            <Card v-for="card in cards" :key="card.key" class="flex items-center gap-4">
                                <div
                                    :class="['flex size-12 shrink-0 items-center justify-center rounded-xl', card.tone]"
                                >
                                    <Icon :name="card.icon" class="size-6" />
                                </div>
                                <div class="min-w-0">
                                    <Heading size="xl"><CountUp :value="totals[card.key]" /></Heading>
                                    <Subheading>{{ card.label }}</Subheading>
                                </div>
                            </Card>
                        </template>
                    </Deferred>
                </div>

                <Card class="space-y-4">
                    <Heading size="lg" :level="3">Users over time</Heading>
                    <Deferred data="timeseries">
                        <template #fallback>
                            <Skeleton class="aspect-[3/1] w-full rounded-lg" />
                        </template>
                        <Text v-if="!timeseries || timeseries.length === 0" class="text-zinc-500 dark:text-zinc-300"
                            >No data for this period.</Text
                        >
                        <Chart
                            v-else
                            :value="timeseries"
                            x="date"
                            y="users"
                            label="Users"
                            class="aspect-[3/1] text-sky-500"
                        />
                    </Deferred>
                </Card>

                <div class="grid grid-cols-1 gap-6 lg:grid-cols-2">
                    <Card class="space-y-4">
                        <Heading size="lg" :level="3">Top countries</Heading>
                        <Deferred data="countries">
                            <template #fallback>
                                <div class="grid gap-3">
                                    <Skeleton v-for="index in 5" :key="index" class="h-6 w-full" />
                                </div>
                            </template>
                            <Text v-if="!countries || countries.length === 0" class="text-zinc-500 dark:text-zinc-300"
                                >No data for this period.</Text
                            >
                            <div v-else class="divide-y divide-zinc-100 dark:divide-white/10">
                                <div
                                    v-for="row in countries"
                                    :key="row.country"
                                    class="flex items-center justify-between gap-3 py-2.5"
                                >
                                    <Text class="truncate">{{ row.country }}</Text>
                                    <Text class="font-medium tabular-nums">{{ number.format(row.users) }}</Text>
                                </div>
                            </div>
                        </Deferred>
                    </Card>

                    <Card class="space-y-4">
                        <Heading size="lg" :level="3">Top pages</Heading>
                        <Deferred data="pages">
                            <template #fallback>
                                <div class="grid gap-3">
                                    <Skeleton v-for="index in 5" :key="index" class="h-10 w-full" />
                                </div>
                            </template>
                            <Text v-if="!pages || pages.length === 0" class="text-zinc-500 dark:text-zinc-300"
                                >No data for this period.</Text
                            >
                            <div v-else class="divide-y divide-zinc-100 dark:divide-white/10">
                                <div
                                    v-for="row in pages"
                                    :key="row.path"
                                    class="flex items-center justify-between gap-3 py-2.5"
                                >
                                    <div class="min-w-0 flex-1">
                                        <Heading class="truncate">{{ row.title }}</Heading>
                                        <Text size="sm" class="truncate text-zinc-500 dark:text-zinc-300">{{
                                            row.path
                                        }}</Text>
                                    </div>
                                    <Text class="font-medium tabular-nums">{{ number.format(row.views) }}</Text>
                                </div>
                            </div>
                        </Deferred>
                    </Card>
                </div>
            </template>

            <Deferred data="visitors">
                <template #fallback>
                    <Skeleton class="aspect-[3/1] w-full rounded-xl" />
                </template>
                <div v-if="visitors" :class="['space-y-6 transition-opacity', loading && 'opacity-50']" data-visitors>
                    <Card v-if="!google" class="space-y-4" data-page-views>
                        <div class="flex items-baseline justify-between gap-3">
                            <Heading size="lg" :level="3">Page views</Heading>
                            <Heading size="xl"><CountUp :value="visitors.views" /></Heading>
                        </div>
                        <Chart
                            :value="visitors.series"
                            x="date"
                            y="value"
                            label="Page views"
                            class="aspect-[3/1] text-sky-500"
                        />
                    </Card>

                    <div class="grid grid-cols-1 gap-6 lg:grid-cols-2">
                        <Card v-if="!google" class="space-y-4" data-top-pages>
                            <Heading size="lg" :level="3">Top pages</Heading>
                            <Text v-if="visitors.pages.length === 0" class="text-zinc-500 dark:text-zinc-300"
                                >No page views in this period.</Text
                            >
                            <div v-else class="divide-y divide-zinc-100 dark:divide-white/10">
                                <div
                                    v-for="row in visitors.pages"
                                    :key="row.path"
                                    class="flex items-center justify-between gap-3 py-2.5"
                                >
                                    <div class="min-w-0 flex-1">
                                        <Heading class="truncate">{{ row.title ?? row.path }}</Heading>
                                        <Text v-if="row.title" size="sm" class="truncate">{{ row.path }}</Text>
                                    </div>
                                    <Text class="font-medium tabular-nums">{{ number.format(row.views) }}</Text>
                                </div>
                            </div>
                        </Card>

                        <Card class="space-y-4" data-clicks>
                            <Heading size="lg" :level="3">Button clicks</Heading>
                            <Text v-if="visitors.elements.length === 0" class="text-zinc-500 dark:text-zinc-300"
                                >No button clicks in this period.</Text
                            >
                            <div v-else class="divide-y divide-zinc-100 dark:divide-white/10">
                                <div
                                    v-for="row in visitors.elements"
                                    :key="`${row.path} ${row.name}`"
                                    class="flex items-center justify-between gap-3 py-2.5"
                                >
                                    <div class="min-w-0 flex-1">
                                        <Heading class="truncate">{{ label(row.name) }}</Heading>
                                        <Text size="sm" class="truncate text-zinc-500 dark:text-zinc-300">{{
                                            row.path
                                        }}</Text>
                                    </div>
                                    <div class="text-end">
                                        <Text class="font-medium tabular-nums">{{ number.format(row.clicks) }}</Text>
                                        <Text size="sm" class="tabular-nums text-zinc-500 dark:text-zinc-300">{{
                                            clickRate(row.clicks, row.impressions)
                                        }}</Text>
                                    </div>
                                </div>
                            </div>
                        </Card>
                    </div>
                </div>
            </Deferred>

            <div class="space-y-6" data-site-activity>
                <Deferred data="activity">
                    <template #fallback><span class="sr-only">Loading</span></template>
                    <template v-if="metrics.length">
                        <div
                            v-if="metrics.length"
                            :class="[
                                'grid gap-4 transition-opacity sm:grid-cols-2 xl:grid-cols-4',
                                loading && 'opacity-50',
                            ]"
                            data-activity-totals
                        >
                            <button
                                v-for="item in metrics"
                                :key="item.key"
                                type="button"
                                :aria-pressed="metric?.key === item.key"
                                :class="[
                                    'flex items-center gap-4 rounded-xl border p-6 text-start shadow-xs transition',
                                    metric?.key === item.key
                                        ? 'border-zinc-800 bg-white ring-1 ring-zinc-800 dark:border-white dark:bg-white/10 dark:ring-white'
                                        : 'border-zinc-200 bg-white hover:border-zinc-400 hover:bg-zinc-50 dark:border-white/10 dark:bg-white/10 dark:hover:border-white/40 dark:hover:bg-white/15',
                                ]"
                                @click="chosen = item.key"
                            >
                                <div
                                    :class="['flex size-12 shrink-0 items-center justify-center rounded-xl', item.tone]"
                                >
                                    <Icon :name="item.icon" class="size-6" />
                                </div>
                                <div class="min-w-0">
                                    <Heading size="xl" class="truncate"><CountUp :value="item.value" /></Heading>
                                    <Subheading class="truncate">
                                        {{ item.label }}<template v-if="item.detail"> · {{ item.detail }}</template>
                                    </Subheading>
                                </div>
                            </button>
                        </div>

                        <Card v-if="metric" class="space-y-4" data-activity-chart>
                            <Heading size="lg" :level="3">{{ metric.label }} over time</Heading>
                            <Chart
                                :value="metric.series"
                                x="date"
                                y="value"
                                :label="metric.label"
                                :class="`aspect-[3/1] ${chartTones[metric.key]}`"
                            />
                        </Card>

                        <div class="grid grid-cols-1 gap-6 lg:grid-cols-2">
                            <Card v-if="activity?.bookings" class="space-y-4" data-bookings-by-service>
                                <Heading size="lg" :level="3">Bookings by service</Heading>
                                <Text
                                    v-if="activity.bookings.by_service.length === 0"
                                    class="text-zinc-500 dark:text-zinc-300"
                                    >No bookings in this period.</Text
                                >
                                <div v-else class="divide-y divide-zinc-100 dark:divide-white/10">
                                    <div
                                        v-for="row in activity.bookings.by_service"
                                        :key="row.name"
                                        class="flex items-center justify-between gap-3 py-2.5"
                                    >
                                        <Text class="truncate">{{ row.name }}</Text>
                                        <Text class="font-medium tabular-nums">{{ number.format(row.count) }}</Text>
                                    </div>
                                </div>
                            </Card>
                        </div>
                    </template>
                </Deferred>
            </div>
        </div>
    </AdminLayout>
</template>
