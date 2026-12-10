<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue';

import { idleClass, pillClass, selectedClass, type Labels, type MonthView } from './types';

const props = defineProps<{
    title: string;
    labels: Labels;
    view: MonthView | null;
    loading: boolean;
    failed: boolean;
    timezone: string;
    selected: string;
}>();

const emit = defineEmits<{
    month: [step: number];
    timezone: [zone: string];
    pick: [value: string];
}>();

const chosenDate = ref('');
const daysList = ref<HTMLElement | null>(null);

const timezones = computed<string[]>(() => {
    let zones: string[] = [];
    try {
        zones = Intl.supportedValuesOf('timeZone');
    } catch {
        zones = [];
    }

    return [...new Set([...zones, props.timezone])].sort();
});

const days = computed(() => props.view?.days ?? []);

const activeDate = computed(() => {
    const dates = days.value.map((day) => day.date);
    const fromSelection = days.value.find((day) => day.times.some((time) => time.value === props.selected))?.date;

    if (dates.includes(chosenDate.value)) {
        return chosenDate.value;
    }

    return fromSelection ?? dates[0] ?? '';
});

const times = computed(() => days.value.find((day) => day.date === activeDate.value)?.times ?? []);

watch(
    () => props.view,
    async () => {
        await nextTick();
        const day = daysList.value?.querySelector<HTMLElement>('[data-selected-day]');
        if (day && daysList.value) {
            daysList.value.scrollTop = day.offsetTop;
        }
    },
);

function changeTimezone(event: Event): void {
    const target = event.target;
    if (target instanceof HTMLSelectElement) {
        chosenDate.value = '';
        emit('timezone', target.value);
    }
}

function changeMonth(step: number): void {
    chosenDate.value = '';
    emit('month', step);
}
</script>

<template>
    <div class="space-y-5" data-booking-calendar>
        <div class="flex flex-wrap items-baseline justify-between gap-2">
            <h3 class="text-lg font-medium">{{ title }}</h3>
            <label
                class="relative inline-flex cursor-pointer items-center gap-1 text-sm text-(--wire-accent)"
                :title="labels.change_timezone"
            >
                <span class="sr-only">{{ labels.times_shown_in }}</span>
                <span aria-hidden="true">{{ timezone.replaceAll('_', ' ') }}</span>
                <svg class="size-4" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
                    <path
                        fill-rule="evenodd"
                        d="M5.22 8.22a.75.75 0 0 1 1.06 0L10 11.94l3.72-3.72a.75.75 0 1 1 1.06 1.06l-4.25 4.25a.75.75 0 0 1-1.06 0L5.22 9.28a.75.75 0 0 1 0-1.06Z"
                        clip-rule="evenodd"
                    />
                </svg>
                <select
                    class="absolute inset-0 cursor-pointer opacity-0"
                    data-booking-timezone
                    :value="timezone"
                    @change="changeTimezone"
                >
                    <option v-for="zone in timezones" :key="zone" :value="zone">{{ zone.replaceAll('_', ' ') }}</option>
                </select>
            </label>
        </div>

        <div class="flex items-center justify-between">
            <button
                type="button"
                class="cursor-pointer rounded-(--wire-btn-radius) bg-(--wire-card-bg) px-3 py-1.5 text-(--wire-card-text) disabled:cursor-default disabled:opacity-30"
                :aria-label="labels.previous_month"
                :disabled="!view?.can_go_back || loading"
                data-booking-previous
                @click="changeMonth(-1)"
            >
                &larr;
            </button>
            <p class="text-xl" data-booking-month>{{ view?.label ?? '' }}</p>
            <button
                type="button"
                class="cursor-pointer rounded-(--wire-btn-radius) bg-(--wire-card-bg) px-3 py-1.5 text-(--wire-card-text) disabled:cursor-default disabled:opacity-30"
                :aria-label="labels.next_month"
                :disabled="!view?.can_go_forward || loading"
                data-booking-next
                @click="changeMonth(1)"
            >
                &rarr;
            </button>
        </div>

        <p v-if="failed" class="opacity-70">{{ labels.failed }}</p>
        <p v-else-if="!view" class="opacity-70">{{ labels.loading }}</p>
        <p v-else-if="days.length === 0" class="opacity-70">{{ labels.no_times }}</p>
        <div v-else class="grid gap-4 sm:grid-cols-[1fr_1px_1fr]" :class="{ 'opacity-60': loading }">
            <div
                ref="daysList"
                class="relative max-h-[19rem] space-y-2 overflow-y-auto overscroll-contain [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
                data-booking-days
            >
                <button
                    v-for="day in days"
                    :key="day.date"
                    type="button"
                    :data-available-day="day.date"
                    :data-selected-day="activeDate === day.date ? '' : undefined"
                    :class="[pillClass, activeDate === day.date ? selectedClass : idleClass]"
                    @click="chosenDate = day.date"
                >
                    {{ day.label }}
                </button>
            </div>

            <div class="hidden bg-current opacity-15 sm:block"></div>

            <div class="grid grid-cols-3 content-start gap-2 sm:grid-cols-2">
                <button
                    v-for="time in times"
                    :key="time.value"
                    type="button"
                    :data-slot="time.value"
                    :class="[pillClass, selected === time.value ? selectedClass : idleClass]"
                    @click="emit('pick', time.value)"
                >
                    {{ time.label }}
                </button>
            </div>
        </div>
    </div>
</template>
