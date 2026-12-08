<script setup lang="ts">
import type { DateValue } from '@internationalized/date';
import {
    CalendarCell,
    CalendarCellTrigger,
    CalendarGrid,
    CalendarGridBody,
    CalendarGridHead,
    CalendarGridRow,
    CalendarHeadCell,
    CalendarRoot,
} from 'reka-ui';
import { computed, shallowRef } from 'vue';
import { cn } from '@/lib/cn';
import { calendarCell, calendarDay, calendarHeadCell } from './calendar';
import CalendarMonth from './CalendarMonth.vue';
import { toDateString, toDateValue, todayValue } from './date';

const props = defineProps<{
    min?: string;
    max?: string;
    selectableHeader?: boolean;
    locale?: string;
    disabled?: boolean;
    class?: string;
}>();

const model = defineModel<string | null>({ default: null });

const value = computed({
    get: () => toDateValue(model.value),
    set: (next: DateValue | undefined) => {
        model.value = toDateString(next);
    },
});

const placeholder = shallowRef<DateValue>(toDateValue(model.value) ?? todayValue());
</script>

<template>
    <CalendarRoot
        v-slot="{ weekDays, grid }"
        v-model="value as never"
        v-model:placeholder="placeholder"
        :min-value="toDateValue(min)"
        :max-value="toDateValue(max)"
        :locale="locale"
        :disabled="disabled"
        :week-starts-on="1"
        fixed-weeks
        :class="cn('inline-grid gap-2', props.class)"
    >
        <CalendarMonth
            :heading="placeholder.toDate('UTC').toLocaleDateString(locale, { month: 'long', year: 'numeric' })"
            :selectable-header="selectableHeader"
            :placeholder="placeholder"
            @prev="placeholder = placeholder.subtract({ months: 1 })"
            @next="placeholder = placeholder.add({ months: 1 })"
            @month="(month) => (placeholder = placeholder.set({ month }))"
            @year="(year) => (placeholder = placeholder.set({ year }))"
        />
        <CalendarGrid v-for="month in grid" :key="month.value.toString()" class="border-separate border-spacing-0.5">
            <CalendarGridHead>
                <CalendarGridRow>
                    <CalendarHeadCell v-for="day in weekDays" :key="day" :class="calendarHeadCell">{{
                        day
                    }}</CalendarHeadCell>
                </CalendarGridRow>
            </CalendarGridHead>
            <CalendarGridBody>
                <CalendarGridRow v-for="(week, index) in month.rows" :key="index">
                    <CalendarCell v-for="day in week" :key="day.toString()" :date="day" :class="calendarCell">
                        <CalendarCellTrigger :day="day" :month="month.value" :class="calendarDay" />
                    </CalendarCell>
                </CalendarGridRow>
            </CalendarGridBody>
        </CalendarGrid>
    </CalendarRoot>
</template>
