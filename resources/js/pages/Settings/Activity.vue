<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';
import EmptyState from '@/components/admin/EmptyState.vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import {
    Badge,
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Dropdown,
    Icon,
    Input,
    Link,
    Menu,
    MenuItem,
    MenuRadio,
    MenuRadioGroup,
    MenuSeparator,
    Table,
    TableCell,
    TableColumn,
    TableColumns,
    TableRow,
    TableRows,
    Text,
} from '@/components/ui';
import type { IconName } from '@/components/ui/icons';
import type { Paginator } from '@/components/ui/pagination';

interface ActivityRow {
    id: number;
    label: string;
    icon: IconName | null;
    actor: string;
    acting_as: string | null;
    via_assistant: boolean;
    subject: string | null;
    subject_url: string | null;
    details: string | null;
    ip: string | null;
    when: string;
}

const props = defineProps<{
    activities: Paginator<ActivityRow>;
    areas: { value: string; label: string; icon: IconName }[];
    staff: { id: number; name: string }[];
    filters: { q: string; area: string; person: string };
    days: number;
}>();

const search = ref(props.filters.q);
const area = ref(props.filters.area);
const person = ref(props.filters.person);

const areaLabel = computed(() => props.areas.find((option) => option.value === area.value)?.label);
const personName = computed(() => props.staff.find((member) => String(member.id) === person.value)?.name);
const filtered = computed(() => props.filters.q !== '' || props.filters.area !== '' || props.filters.person !== '');

function visit(): void {
    const query = { q: search.value, area: area.value, person: person.value };
    const params = Object.fromEntries(Object.entries(query).filter(([, value]) => value !== ''));

    router.get('/admin/settings/activity', params, { preserveState: true, preserveScroll: true, replace: true });
}

let timer: ReturnType<typeof setTimeout> | undefined;
watch(search, () => {
    clearTimeout(timer);
    timer = setTimeout(visit, 300);
});
watch([area, person], visit);

function clearFilters(): void {
    area.value = '';
    person.value = '';
}
</script>

<template>
    <AdminLayout title="Activity log">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>Activity log</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <div class="grid gap-6">
            <div class="flex flex-wrap items-center gap-3">
                <Dropdown>
                    <template #trigger>
                        <Button size="sm" icon="funnel" icon-variant="outline" class="shrink-0">Filter</Button>
                    </template>
                    <Menu>
                        <MenuRadioGroup v-model="area" heading="Area">
                            <MenuRadio value="">All</MenuRadio>
                            <MenuRadio v-for="option in areas" :key="option.value" :value="option.value">{{
                                option.label
                            }}</MenuRadio>
                        </MenuRadioGroup>
                        <MenuSeparator />
                        <MenuRadioGroup v-model="person" heading="Person">
                            <MenuRadio value="">Anyone</MenuRadio>
                            <MenuRadio v-for="member in staff" :key="member.id" :value="String(member.id)">{{
                                member.name
                            }}</MenuRadio>
                        </MenuRadioGroup>
                        <template v-if="area !== '' || person !== ''">
                            <MenuSeparator />
                            <MenuItem icon="x-mark" @select="clearFilters">Clear filters</MenuItem>
                        </template>
                    </Menu>
                </Dropdown>
                <Badge v-if="areaLabel" as="button" size="sm" icon="x-mark" @click="area = ''">{{ areaLabel }}</Badge>
                <Badge v-if="personName" as="button" size="sm" icon="x-mark" @click="person = ''">{{
                    personName
                }}</Badge>

                <Input
                    v-model="search"
                    icon="magnifying-glass"
                    size="sm"
                    placeholder="Search..."
                    clearable
                    class="ms-auto min-w-40 flex-1 sm:w-52 sm:flex-none"
                />
            </div>

            <Table :paginate="activities" class="md:[&_table]:table-fixed">
                <TableColumns>
                    <TableColumn class="w-40">When</TableColumn>
                    <TableColumn class="w-48">Who</TableColumn>
                    <TableColumn>What</TableColumn>
                    <TableColumn>Subject</TableColumn>
                </TableColumns>
                <TableRows>
                    <TableRow v-for="activity in activities.data" :key="activity.id">
                        <TableCell class="whitespace-nowrap">
                            <div>{{ activity.when }}</div>
                            <Text v-if="activity.ip" size="sm" class="tabular-nums">{{ activity.ip }}</Text>
                        </TableCell>
                        <TableCell>
                            <Text variant="strong" class="truncate">{{ activity.actor }}</Text>
                            <Text v-if="activity.acting_as" size="sm" class="truncate"
                                >as {{ activity.acting_as }}</Text
                            >
                            <Badge v-if="activity.via_assistant" color="violet" size="sm">AI assistant</Badge>
                        </TableCell>
                        <TableCell>
                            <div class="flex min-w-0 items-start gap-2">
                                <Icon
                                    v-if="activity.icon"
                                    :name="activity.icon"
                                    variant="micro"
                                    class="mt-0.5 shrink-0 text-zinc-400"
                                />
                                <div class="min-w-0">
                                    <div>{{ activity.label }}</div>
                                    <Text
                                        v-if="activity.details"
                                        size="sm"
                                        class="truncate"
                                        :title="activity.details"
                                        >{{ activity.details }}</Text
                                    >
                                </div>
                            </div>
                        </TableCell>
                        <TableCell>
                            <Link v-if="activity.subject_url" :href="activity.subject_url" class="block truncate">{{
                                activity.subject
                            }}</Link>
                            <Text v-else class="truncate" :title="activity.subject ?? undefined">{{
                                activity.subject ?? '—'
                            }}</Text>
                        </TableCell>
                    </TableRow>
                </TableRows>
            </Table>
            <EmptyState
                v-if="activities.data.length === 0"
                icon="clock"
                :heading="filtered ? 'Nothing matches' : 'No activity yet'"
                :text="filtered ? 'Try another search or filter.' : 'Changes made in the admin show up here.'"
            />

            <Text size="sm">Entries are kept for {{ days }} days.</Text>
        </div>
    </AdminLayout>
</template>
