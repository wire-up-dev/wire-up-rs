<script setup lang="ts">
import { type DateValue, startOfWeek } from '@internationalized/date';
import {
    CalendarCell,
    CalendarCellTrigger,
    CalendarGrid,
    CalendarGridBody,
    CalendarGridHead,
    CalendarGridRow,
    CalendarHeadCell,
    CalendarNext,
    CalendarPrev,
    CalendarRoot,
    PopoverContent,
    PopoverPortal,
    PopoverRoot,
    PopoverTrigger,
} from 'reka-ui';
import { computed, ref, shallowRef } from 'vue';
import { cn } from '@/lib/cn';
import { showDay } from '@/lib/time';
import {
    pickerCellSize,
    pickerHeadCell,
    pickerNavButton,
    pickerPopover,
    pickerTrigger,
    pickerWeekday,
} from './calendar';
import { toDateValue, todayValue } from './date';
import Icon from './Icon.vue';

const props = withDefaults(
    defineProps<{
        id?: string;
        label?: string;
        describedBy?: string;
        min?: string;
        max?: string;
        locale?: string;
        placeholder?: string;
        size?: 'base' | 'sm';
        selectableHeader?: boolean;
        withToday?: boolean;
        clearable?: boolean;
        disabled?: boolean;
        invalid?: boolean;
    }>(),
    { size: 'base', placeholder: 'Select a date' },
);

const model = defineModel<string | null>({ default: null });

const open = ref(false);

const locale = computed(() => props.locale ?? 'en');
const region = computed(() => props.locale ?? navigator.language);

const weekStartsOn = computed(() => startOfWeek(todayValue(), region.value).toDate('UTC').getUTCDay() as 0);

const selected = computed(() => toDateValue(model.value));

const placeholderDate = shallowRef<DateValue>(todayValue());

const today = todayValue();

const display = computed(() => (selected.value ? showDay(selected.value.toDate('UTC'), { timeZone: 'UTC' }) : null));

const monthOptions = computed(() =>
    Array.from({ length: 12 }, (_, index) => ({
        value: index + 1,
        label: new Date(Date.UTC(2000, index, 1)).toLocaleDateString(locale.value, { month: 'short', timeZone: 'UTC' }),
    })),
);

const yearOptions = computed(() =>
    Array.from({ length: 121 }, (_, index) => today.year - 100 + index).filter(
        (year) => year >= (toDateValue(props.min)?.year ?? 0) && year <= (toDateValue(props.max)?.year ?? 9999),
    ),
);

function onOpen(value: boolean) {
    open.value = value;

    if (value) {
        const start = selected.value ?? todayValue();
        const first = toDateValue(props.min);

        placeholderDate.value = first && start.compare(first) < 0 ? first : start;
    }
}

function select(value: DateValue | undefined) {
    if (value) {
        model.value = value.toString();
        open.value = false;
    }
}

function goToToday() {
    placeholderDate.value = todayValue();
}

function clear() {
    model.value = null;
}

function heading(value: DateValue): string {
    return value.toDate('UTC').toLocaleDateString(locale.value, { month: 'long', year: 'numeric', timeZone: 'UTC' });
}

const headerSelect =
    'h-10 appearance-none rounded-lg border-0 bg-zinc-100 py-0 ps-3 pe-[1.35rem] text-base font-medium text-zinc-800 sm:h-8 sm:ps-2 sm:text-sm dark:bg-white/10 dark:text-white dark:[&>option]:bg-zinc-700';
</script>

<template>
    <PopoverRoot :open="open" @update:open="onOpen">
        <PopoverTrigger as-child>
            <button
                :id="id"
                type="button"
                :class="['@container', pickerTrigger(size, invalid)]"
                :disabled="disabled"
                :aria-label="[label, display ?? placeholder].filter(Boolean).join(', ')"
                :aria-invalid="invalid ? 'true' : undefined"
                :aria-describedby="describedBy"
                @keydown.delete.prevent="clearable && clear()"
            >
                <Icon
                    name="calendar"
                    variant="mini"
                    :class="
                        disabled ? 'me-2 text-zinc-200 dark:text-white/40' : 'me-2 text-zinc-400/75 dark:text-white/60'
                    "
                />
                <span
                    v-if="display"
                    class="flex-1 truncate text-start text-zinc-700 dark:text-white"
                    :class="disabled && 'text-zinc-500 dark:text-zinc-400'"
                    >{{ display }}</span
                >
                <span v-else class="flex-1 truncate text-start text-zinc-500 dark:text-white/68">{{
                    placeholder
                }}</span>
                <span
                    v-if="clearable && display && !disabled"
                    role="button"
                    tabindex="-1"
                    aria-label="Clear date"
                    :class="
                        cn(
                            'ms-2 inline-flex shrink-0 items-center justify-center rounded-md text-zinc-400 hover:bg-zinc-800/5 hover:text-zinc-800 dark:hover:bg-white/15 dark:hover:text-white',
                            size === 'sm' ? '-me-1 size-6' : '-me-2 size-8',
                        )
                    "
                    @click.prevent.stop="clear"
                >
                    <Icon name="x-mark" variant="micro" />
                </span>
                <Icon
                    name="chevron-down"
                    variant="mini"
                    :class="
                        cn(
                            disabled
                                ? 'ms-2 -me-1 text-zinc-200 dark:text-white/40'
                                : 'ms-2 -me-1 text-zinc-400/75 group-hover/date-picker:text-zinc-800 dark:text-white/60 dark:group-hover/date-picker:text-white',
                            clearable && display && !disabled && '@max-[11.5rem]:hidden',
                        )
                    "
                />
            </button>
        </PopoverTrigger>
        <PopoverPortal>
            <PopoverContent
                @open-auto-focus.prevent
                align="start"
                :side-offset="6"
                :collision-padding="8"
                :class="pickerPopover"
            >
                <CalendarRoot
                    initial-focus
                    v-slot="{ weekDays, grid }"
                    :model-value="selected"
                    :placeholder="placeholderDate"
                    :min-value="toDateValue(min)"
                    :max-value="toDateValue(max)"
                    :locale="locale"
                    :week-starts-on="weekStartsOn"
                    weekday-format="short"
                    class="relative"
                    @update:model-value="(value) => select(value as DateValue | undefined)"
                    @update:placeholder="(value: DateValue) => (placeholderDate = value)"
                >
                    <div class="absolute inset-x-0 top-0 z-10 flex items-center justify-between p-2">
                        <div class="flex items-center gap-2">
                            <template v-if="selectableHeader">
                                <div class="relative">
                                    <select
                                        :value="placeholderDate.month"
                                        :class="headerSelect"
                                        aria-label="Month"
                                        @change="
                                            placeholderDate = placeholderDate.set({
                                                month: Number(($event.target as HTMLSelectElement).value),
                                            })
                                        "
                                    >
                                        <option v-for="month in monthOptions" :key="month.value" :value="month.value">
                                            {{ month.label }}
                                        </option>
                                    </select>
                                    <Icon
                                        name="chevron-down"
                                        variant="micro"
                                        class="pointer-events-none absolute top-1/2 right-1 -translate-y-1/2 text-zinc-800/25 dark:text-white/40"
                                    />
                                </div>
                                <div class="relative">
                                    <select
                                        :value="placeholderDate.year"
                                        :class="headerSelect"
                                        aria-label="Year"
                                        @change="
                                            placeholderDate = placeholderDate.set({
                                                year: Number(($event.target as HTMLSelectElement).value),
                                            })
                                        "
                                    >
                                        <option v-for="year in yearOptions" :key="year" :value="year">
                                            {{ year }}
                                        </option>
                                    </select>
                                    <Icon
                                        name="chevron-down"
                                        variant="micro"
                                        class="pointer-events-none absolute top-1/2 right-1 -translate-y-1/2 text-zinc-800/25 dark:text-white/40"
                                    />
                                </div>
                            </template>
                        </div>
                        <div class="flex items-center">
                            <button
                                v-if="withToday"
                                type="button"
                                :class="pickerNavButton"
                                aria-label="Today"
                                @click="goToToday"
                            >
                                <span class="relative">
                                    <span
                                        class="absolute inset-0 mt-[3px] flex items-center justify-center text-[.5625rem] font-semibold"
                                        >{{ today.day }}</span
                                    >
                                    <svg width="20" height="20" viewBox="0 0 20 20" fill="none" aria-hidden="true">
                                        <path
                                            fill-rule="evenodd"
                                            clip-rule="evenodd"
                                            d="M5.75 2C5.94891 2 6.13968 2.07902 6.28033 2.21967C6.42098 2.36032 6.5 2.55109 6.5 2.75V4H13.5V2.75C13.5 2.55109 13.579 2.36032 13.7197 2.21967C13.8603 2.07902 14.0511 2 14.25 2C14.4489 2 14.6397 2.07902 14.7803 2.21967C14.921 2.36032 15 2.55109 15 2.75V4H15.25C15.9793 4 16.6788 4.28973 17.1945 4.80546C17.7103 5.32118 18 6.02065 18 6.75V15.25C18 15.9793 17.7103 16.6788 17.1945 17.1945C16.6788 17.7103 15.9793 18 15.25 18H4.75C4.02065 18 3.32118 17.7103 2.80546 17.1945C2.28973 16.6788 2 15.9793 2 15.25V6.75C2 6.02065 2.28973 5.32118 2.80546 4.80546C3.32118 4.28973 4.02065 4 4.75 4H5V2.75C5 2.55109 5.07902 2.36032 5.21967 2.21967C5.36032 2.07902 5.55109 2 5.75 2ZM4.75 6.5C4.06 6.5 3.5 7.06 3.5 7.75V15.25C3.5 15.94 4.06 16.5 4.75 16.5H15.25C15.94 16.5 16.5 15.94 16.5 15.25V7.75C16.5 7.06 15.94 6.5 15.25 6.5H4.75Z"
                                            fill="currentColor"
                                        />
                                    </svg>
                                </span>
                            </button>
                            <CalendarPrev :class="pickerNavButton" aria-label="Previous month">
                                <Icon name="chevron-left" variant="mini" />
                            </CalendarPrev>
                            <CalendarNext :class="pickerNavButton" aria-label="Next month">
                                <Icon name="chevron-right" variant="mini" />
                            </CalendarNext>
                        </div>
                    </div>

                    <div class="relative flex justify-center gap-4 p-2">
                        <div v-for="month in grid" :key="month.value.toString()">
                            <div
                                class="mb-2 flex h-10 items-center px-2 sm:h-8"
                                :class="selectableHeader && 'opacity-0'"
                            >
                                <div class="text-sm font-medium text-zinc-800 dark:text-white">
                                    {{ heading(month.value) }}
                                </div>
                            </div>
                            <CalendarGrid class="block">
                                <CalendarGridHead class="block">
                                    <CalendarGridRow class="flex w-full">
                                        <CalendarHeadCell v-for="day in weekDays" :key="day" :class="pickerHeadCell">{{
                                            pickerWeekday(day, locale)
                                        }}</CalendarHeadCell>
                                    </CalendarGridRow>
                                </CalendarGridHead>
                                <CalendarGridBody class="block">
                                    <CalendarGridRow
                                        v-for="(week, index) in month.rows"
                                        :key="index"
                                        class="flex w-full not-first:mt-1"
                                    >
                                        <CalendarCell v-for="day in week" :key="day.toString()" :date="day" class="p-0">
                                            <CalendarCellTrigger
                                                v-slot="{ dayValue }"
                                                :day="day"
                                                :month="month.value"
                                                :class="
                                                    cn(
                                                        pickerCellSize,
                                                        'group/day flex items-center justify-center rounded-lg p-0 text-sm font-medium text-zinc-800 hover:bg-zinc-800/5 data-[disabled]:pointer-events-none data-[disabled]:text-zinc-400 data-[outside-view]:opacity-65 data-[selected]:bg-accent data-[selected]:text-accent-foreground data-[unavailable]:line-through dark:text-white dark:hover:bg-white/5 dark:data-[disabled]:text-zinc-500',
                                                    )
                                                "
                                            >
                                                <span class="relative">
                                                    {{ dayValue }}
                                                    <span
                                                        class="absolute inset-x-0 bottom-[-3px] hidden justify-center group-data-[today]/day:flex"
                                                    >
                                                        <span
                                                            class="size-1 rounded-full bg-zinc-800 group-data-[selected]/day:bg-accent-foreground dark:bg-white"
                                                        />
                                                    </span>
                                                </span>
                                            </CalendarCellTrigger>
                                        </CalendarCell>
                                    </CalendarGridRow>
                                </CalendarGridBody>
                            </CalendarGrid>
                        </div>
                    </div>
                </CalendarRoot>
            </PopoverContent>
        </PopoverPortal>
    </PopoverRoot>
</template>
