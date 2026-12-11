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
    DatePicker,
    Heading,
    Icon,
    Subheading,
    Text,
} from '@/components/ui';
import { todayValue } from '@/components/ui/date';
import type { IconName } from '@/components/ui/icons';

type Totals = { active_users: number; new_users: number; sessions: number; page_views: number };

const props = defineProps<{
    period: { start: string; end: string };
    totals?: Totals | null;
    timeseries?: { date: string; users: number }[] | null;
    countries?: { country: string; users: number }[] | null;
    pages?: { path: string; title: string; views: number }[] | null;
}>();

const number = new Intl.NumberFormat();
const today = todayValue().toString();
const range = ref<{ start: string; end: string } | null>({ ...props.period });
const loading = ref(false);

const unavailable = computed(
    () => props.totals === null || props.timeseries === null || props.countries === null || props.pages === null,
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
            only: ['period', 'totals', 'timeseries', 'countries', 'pages'],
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
                    <Heading size="xl" :level="1">Analytics</Heading>
                    <Subheading>Visitor stats from Google Analytics.</Subheading>
                </div>
                <div class="flex w-full items-center gap-3 sm:w-auto">
                    <Icon v-if="loading" name="arrow-path" class="size-5 shrink-0 animate-spin text-zinc-400" />
                    <div class="w-full sm:w-64">
                        <DatePicker
                            v-model="range"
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
                    <Button size="sm" href="/admin/settings/integrations">Open integrations</Button>
                </template>
            </Callout>

            <template v-else>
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
                                    <Heading size="xl" class="tabular-nums">{{
                                        number.format(totals[card.key])
                                    }}</Heading>
                                    <Subheading>{{ card.label }}</Subheading>
                                </div>
                            </Card>
                        </template>
                    </Deferred>
                </div>

                <Card class="space-y-4">
                    <Heading size="lg">Users over time</Heading>
                    <Deferred data="timeseries">
                        <template #fallback>
                            <Skeleton class="aspect-[3/1] w-full rounded-lg" />
                        </template>
                        <Text v-if="!timeseries || timeseries.length === 0" class="text-zinc-500 dark:text-zinc-400"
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

                <div class="grid gap-6 lg:grid-cols-2">
                    <Card class="space-y-4">
                        <Heading size="lg">Top countries</Heading>
                        <Deferred data="countries">
                            <template #fallback>
                                <div class="grid gap-3">
                                    <Skeleton v-for="index in 5" :key="index" class="h-6 w-full" />
                                </div>
                            </template>
                            <Text v-if="!countries || countries.length === 0" class="text-zinc-500 dark:text-zinc-400"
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
                        <Heading size="lg">Top pages</Heading>
                        <Deferred data="pages">
                            <template #fallback>
                                <div class="grid gap-3">
                                    <Skeleton v-for="index in 5" :key="index" class="h-10 w-full" />
                                </div>
                            </template>
                            <Text v-if="!pages || pages.length === 0" class="text-zinc-500 dark:text-zinc-400"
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
                                        <Text size="sm" class="truncate text-zinc-500 dark:text-zinc-400">{{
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
        </div>
    </AdminLayout>
</template>
