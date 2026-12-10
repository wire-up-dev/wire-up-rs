<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { warnWhenDirty } from '@/lib/dirty';
import {
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    FieldError,
    Heading,
    Input,
    Select,
    SelectOption,
    Text,
} from '@/components/ui';

interface Range {
    start: string;
    end: string;
}

interface ClosedRange {
    from: string;
    to: string;
}

interface AvailabilityForm {
    timezone: string;
    hours: Record<string, Range[]>;
    interval: number;
    buffer: number;
    notice: number;
    days_ahead: number;
    cutoff: number;
    reminder: number;
    closed: ClosedRange[];
}

const props = defineProps<{
    form: AvailabilityForm;
    weekdays: { value: string; label: string }[];
    timezones: string[];
    intervals: number[];
    buffers: number[];
    feed_url: string;
    can_edit: boolean;
}>();

const form = useForm<AvailabilityForm>(JSON.parse(JSON.stringify(props.form)));

warnWhenDirty(() => form.isDirty && !form.processing);

function error(key: string): string | undefined {
    return (form.errors as Record<string, string | undefined>)[key];
}

function minutes(count: number): string {
    return count === 1 ? '1 minute' : `${count} minutes`;
}

function addRange(weekday: string): void {
    (form.hours[weekday] ??= []).push({ start: '09:00', end: '17:00' });
}

function removeRange(weekday: string, index: number): void {
    form.hours[weekday]?.splice(index, 1);
}

function today(): string {
    const now = new Date();

    return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
}

function addClosed(): void {
    form.closed.push({ from: today(), to: today() });
}

function update(): void {
    form.put('/admin/settings/bookings', {
        preserveScroll: true,
        onSuccess: () => form.defaults(),
    });
}

function newFeedLink(): void {
    router.post('/admin/settings/bookings/feed', {}, { preserveScroll: true });
}
</script>

<template>
    <AdminLayout title="Availability">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>Availability</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <form class="max-w-2xl space-y-10" @submit.prevent="update">
            <Select
                v-model="form.timezone"
                variant="listbox"
                searchable
                label="Your time zone"
                description="Your hours below are in this time zone. Visitors see times in their own."
                :error="form.errors.timezone"
            >
                <SelectOption v-for="zone in timezones" :key="zone" :value="zone">{{
                    zone.replaceAll('_', ' ')
                }}</SelectOption>
            </Select>

            <div class="space-y-4">
                <Heading>Weekly hours</Heading>
                <div
                    v-for="weekday in weekdays"
                    :key="weekday.value"
                    class="flex flex-wrap items-start gap-4 border-b border-zinc-100 pb-4 dark:border-white/5"
                    :data-weekday="weekday.value"
                >
                    <Text variant="strong" class="w-28 pt-2">{{ weekday.label }}</Text>
                    <div class="flex-1 space-y-2">
                        <template v-for="(range, index) in form.hours[weekday.value] ?? []" :key="index">
                            <div class="flex items-start gap-2">
                                <Input
                                    v-model="range.start"
                                    size="sm"
                                    aria-label="Start"
                                    placeholder="09:00"
                                    class="max-w-24"
                                />
                                <span class="pt-1.5">–</span>
                                <Input
                                    v-model="range.end"
                                    size="sm"
                                    aria-label="End"
                                    placeholder="17:00"
                                    class="max-w-24"
                                />
                                <Button
                                    size="sm"
                                    variant="ghost"
                                    icon="x-mark"
                                    aria-label="Remove"
                                    @click="removeRange(weekday.value, index)"
                                />
                            </div>
                            <FieldError :message="error(`hours.${weekday.value}.${index}.start`)" />
                            <FieldError :message="error(`hours.${weekday.value}.${index}.end`)" />
                        </template>
                        <Text v-if="(form.hours[weekday.value] ?? []).length === 0" class="pt-2">Closed</Text>
                    </div>
                    <Button size="sm" variant="ghost" icon="plus" @click="addRange(weekday.value)">Add hours</Button>
                </div>
            </div>

            <div class="grid gap-6 sm:grid-cols-2">
                <Select v-model="form.interval" label="Start times every" :error="form.errors.interval">
                    <SelectOption v-for="option in intervals" :key="option" :value="option">{{
                        minutes(option)
                    }}</SelectOption>
                </Select>
                <Select v-model="form.buffer" label="Break after each booking" :error="form.errors.buffer">
                    <SelectOption v-for="option in buffers" :key="option" :value="option">{{
                        option === 0 ? 'None' : minutes(option)
                    }}</SelectOption>
                </Select>
                <Input
                    v-model="form.notice"
                    type="number"
                    min="0"
                    label="Book at least this many hours ahead"
                    :error="form.errors.notice"
                />
                <Input
                    v-model="form.days_ahead"
                    type="number"
                    min="1"
                    label="Book up to this many days ahead"
                    :error="form.errors.days_ahead"
                />
                <Input
                    v-model="form.cutoff"
                    type="number"
                    min="0"
                    label="Visitors can cancel or move until this many hours before"
                    :error="form.errors.cutoff"
                />
                <Input
                    v-model="form.reminder"
                    type="number"
                    min="0"
                    label="Send a reminder this many hours before"
                    description="0 sends no reminder."
                    :error="form.errors.reminder"
                />
            </div>

            <div class="space-y-3">
                <Heading>Closed days</Heading>
                <div v-for="(range, index) in form.closed" :key="index" class="flex flex-wrap items-start gap-2">
                    <Input v-model="range.from" type="date" size="sm" aria-label="From" />
                    <span class="pt-1.5">–</span>
                    <Input v-model="range.to" type="date" size="sm" aria-label="To" />
                    <Button
                        size="sm"
                        variant="ghost"
                        icon="x-mark"
                        aria-label="Remove"
                        @click="form.closed.splice(index, 1)"
                    />
                    <FieldError
                        class="w-full"
                        :message="error(`closed.${index}.from`) ?? error(`closed.${index}.to`)"
                    />
                </div>
                <Button size="sm" icon="plus" @click="addClosed">Add closed days</Button>
            </div>

            <div v-if="can_edit">
                <Button type="submit" variant="primary" icon="check" :loading="form.processing">Update</Button>
            </div>
        </form>

        <div class="mt-12 max-w-2xl space-y-3" data-calendar-feed>
            <Heading>Calendar feed</Heading>
            <Text
                >Subscribe to this private link in Google Calendar, Apple Calendar or Outlook to see your bookings
                there. Anyone with the link can see them.</Text
            >
            <Input v-if="feed_url !== ''" :model-value="feed_url" readonly copyable aria-label="Calendar link" />
            <Button v-if="can_edit" size="sm" icon="arrow-path" @click="newFeedLink">{{
                feed_url === '' ? 'Make a calendar link' : 'Make a new link'
            }}</Button>
        </div>
    </AdminLayout>
</template>
