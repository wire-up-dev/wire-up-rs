<script setup lang="ts">
import { type DateValue, startOfMonth, startOfWeek } from '@internationalized/date';
import {
    PopoverContent,
    PopoverPortal,
    PopoverRoot,
    PopoverTrigger,
    RangeCalendarCell,
    RangeCalendarCellTrigger,
    RangeCalendarGrid,
    RangeCalendarGridBody,
    RangeCalendarGridHead,
    RangeCalendarGridRow,
    RangeCalendarHeadCell,
    RangeCalendarNext,
    RangeCalendarPrev,
    RangeCalendarRoot,
    type DateRange,
} from 'reka-ui';
import { computed, onBeforeUnmount, onMounted, ref, shallowRef } from 'vue';
import { cn } from '@/lib/cn';
import {
    pickerCellSize,
    pickerHeadCell,
    pickerNavButton,
    pickerPopover,
    pickerTrigger,
    pickerWeekday,
} from './calendar';
import { type DateRangeStrings, presets as buildPresets, toDateValue, todayValue, formatDays } from './date';
import Icon from './Icon.vue';

const props = withDefaults(
    defineProps<{
        id?: string;
        label?: string;
        describedBy?: string;
        min?: string;
        max?: string;
        presets?: string;
        months?: number;
        locale?: string;
        placeholder?: string;
        size?: 'base' | 'sm';
        clearable?: boolean;
        disabled?: boolean;
        invalid?: boolean;
    }>(),
    { months: 2, size: 'base', placeholder: 'Select a date range' },
);

const model = defineModel<DateRangeStrings | null>({ default: null });

const open = ref(false);

const locale = computed(() => props.locale ?? 'en');
const region = computed(() => props.locale ?? navigator.language);

const wide = ref(true);
let media: MediaQueryList | null = null;
const syncWide = () => (wide.value = media?.matches ?? true);

onMounted(() => {
    media = window.matchMedia('(min-width: 640px)');
    syncWide();
    media.addEventListener('change', syncWide);
});

onBeforeUnmount(() => media?.removeEventListener('change', syncWide));

const visibleMonths = computed(() => (wide.value ? props.months : 1));

const weekStartsOn = computed(() => startOfWeek(todayValue(), region.value).toDate('UTC').getUTCDay() as 0);

const draft = shallowRef<DateRange>({ start: undefined, end: undefined });

const placeholderDate = shallowRef<DateValue>(todayValue());

const presetList = computed(() => (props.presets ? buildPresets(props.presets, region.value) : []));

const activePreset = computed(() => {
    const current = model.value;

    return presetList.value.find((preset) => {
        const value = preset.range();

        return current?.start === value.start && current?.end === value.end;
    })?.name;
});

const display = computed(() => {
    const start = toDateValue(model.value?.start);
    const end = toDateValue(model.value?.end);

    if (!start || !end) {
        return null;
    }

    if (activePreset.value === 'allTime') {
        return presetList.value.find((preset) => preset.name === 'allTime')?.label ?? null;
    }

    return formatDays(start, end);
});

function onOpen(value: boolean) {
    open.value = value;

    if (!value) {
        return;
    }

    const start = toDateValue(model.value?.start);
    const end = toDateValue(model.value?.end);

    draft.value = { start, end };

    const anchor = activePreset.value === 'allTime' || !end ? todayValue() : end;

    placeholderDate.value = startOfMonth(anchor).subtract({ months: visibleMonths.value - 1 });
}

function focusDay(event: Event) {
    event.preventDefault();

    const calendar = event.currentTarget as HTMLElement;
    const day = ['[data-selected]', '[data-today]', '']
        .map((state) =>
            calendar.querySelector<HTMLElement>(
                `[data-reka-calendar-cell-trigger]${state}:not([data-outside-view], [data-disabled])`,
            ),
        )
        .find(Boolean);

    day?.focus();
}

function select(value: DateRange) {
    draft.value = value;

    if (value.start && value.end) {
        model.value = { start: value.start.toString(), end: value.end.toString() };
        open.value = false;
    }
}

function applyPreset(value: DateRangeStrings) {
    model.value = value;
    open.value = false;
}

function choosePreset(event: Event) {
    const preset = presetList.value.find((item) => item.name === (event.target as HTMLSelectElement).value);

    if (preset) {
        applyPreset(preset.range());
    }
}

function clear() {
    model.value = null;
}

function heading(value: DateValue): string {
    return value.toDate('UTC').toLocaleDateString(locale.value, { month: 'long', year: 'numeric', timeZone: 'UTC' });
}
</script>

<template>
    <PopoverRoot :open="open" @update:open="onOpen">
        <PopoverTrigger as-child>
            <button
                :id="id"
                type="button"
                :class="pickerTrigger(size, invalid)"
                :disabled="disabled"
                :aria-label="[label, display ?? placeholder].filter(Boolean).join(', ')"
                :aria-invalid="invalid ? 'true' : undefined"
                :aria-describedby="describedBy"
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
                        disabled
                            ? 'ms-2 -me-1 text-zinc-200 dark:text-white/40'
                            : 'ms-2 -me-1 text-zinc-400/75 group-hover/date-picker:text-zinc-800 dark:text-white/60 dark:group-hover/date-picker:text-white'
                    "
                />
            </button>
        </PopoverTrigger>
        <PopoverPortal>
            <PopoverContent
                @open-auto-focus="focusDay"
                align="end"
                :side-offset="6"
                :collision-padding="8"
                :class="pickerPopover"
            >
                <div class="grid sm:grid-cols-[auto_1fr]">
                    <div
                        v-if="presetList.length"
                        role="radiogroup"
                        class="flex min-w-[120px] flex-col gap-1 border-e border-zinc-200 p-2 max-sm:hidden dark:border-zinc-600"
                    >
                        <button
                            v-for="preset in presetList"
                            :key="preset.name"
                            type="button"
                            role="radio"
                            :aria-checked="activePreset === preset.name"
                            :class="
                                cn(
                                    'rounded-lg px-2 py-1.5 text-start text-sm font-medium whitespace-nowrap',
                                    activePreset === preset.name
                                        ? 'bg-accent text-accent-foreground'
                                        : 'text-zinc-600 hover:bg-zinc-100 hover:text-zinc-800 dark:text-zinc-300 dark:hover:bg-white/5 dark:hover:text-white',
                                )
                            "
                            @click="applyPreset(preset.range())"
                        >
                            {{ preset.label }}
                        </button>
                    </div>
                    <div v-else class="max-sm:hidden" />

                    <RangeCalendarRoot
                        v-slot="{ weekDays, grid }"
                        :model-value="draft"
                        :placeholder="placeholderDate"
                        :min-value="toDateValue(min)"
                        :max-value="toDateValue(max)"
                        :locale="locale"
                        :number-of-months="visibleMonths"
                        :week-starts-on="weekStartsOn"
                        weekday-format="short"
                        class="relative"
                        @update:model-value="select"
                        @update:placeholder="(value: DateValue) => (placeholderDate = value)"
                    >
                        <div class="absolute inset-x-0 top-0 z-10 flex justify-end p-2">
                            <RangeCalendarPrev :class="pickerNavButton" aria-label="Previous month">
                                <Icon name="chevron-left" variant="mini" />
                            </RangeCalendarPrev>
                            <RangeCalendarNext :class="pickerNavButton" aria-label="Next month">
                                <Icon name="chevron-right" variant="mini" />
                            </RangeCalendarNext>
                        </div>

                        <div class="relative flex justify-center gap-4 p-2">
                            <div v-for="month in grid" :key="month.value.toString()">
                                <div class="mb-2 flex h-10 items-center px-2 sm:h-8">
                                    <div class="text-sm font-medium text-zinc-800 dark:text-white">
                                        {{ heading(month.value) }}
                                    </div>
                                </div>
                                <RangeCalendarGrid class="block">
                                    <RangeCalendarGridHead class="block">
                                        <RangeCalendarGridRow class="flex w-full">
                                            <RangeCalendarHeadCell
                                                v-for="day in weekDays"
                                                :key="day"
                                                :class="pickerHeadCell"
                                                >{{ pickerWeekday(day, locale) }}</RangeCalendarHeadCell
                                            >
                                        </RangeCalendarGridRow>
                                    </RangeCalendarGridHead>
                                    <RangeCalendarGridBody class="block">
                                        <RangeCalendarGridRow
                                            v-for="(week, index) in month.rows"
                                            :key="index"
                                            class="flex w-full not-first:mt-1"
                                        >
                                            <RangeCalendarCell
                                                v-for="day in week"
                                                :key="day.toString()"
                                                :date="day"
                                                class="p-0 first:[&>*]:rounded-s-lg last:[&>*]:rounded-e-lg"
                                            >
                                                <RangeCalendarCellTrigger
                                                    v-slot="{ dayValue }"
                                                    :day="day"
                                                    :month="month.value"
                                                    :class="
                                                        cn(
                                                            pickerCellSize,
                                                            'group/day flex items-center justify-center p-0 text-sm font-medium text-zinc-800 outline-offset-0 data-[disabled]:pointer-events-none data-[outside-view]:opacity-65 data-[unavailable]:line-through dark:text-white',
                                                            'data-[highlighted]:bg-zinc-100 data-[selected]:bg-zinc-100 data-[outside-view]:bg-transparent! dark:data-[highlighted]:bg-white/10 dark:data-[selected]:bg-white/10',
                                                            'data-[highlighted-end]:rounded-e-lg data-[highlighted-start]:rounded-s-lg data-[selection-end]:rounded-e-lg data-[selection-start]:rounded-s-lg',
                                                        )
                                                    "
                                                >
                                                    <span
                                                        class="relative flex size-full items-center justify-center rounded-lg group-data-[outside-view]/day:bg-transparent! group-data-[outside-view]/day:text-zinc-800! group-hover/day:bg-zinc-800/5 dark:group-data-[outside-view]/day:text-white! group-data-[disabled]/day:text-zinc-400 group-data-[selection-end]/day:bg-accent group-data-[selection-end]/day:text-accent-foreground group-data-[selection-start]/day:bg-accent group-data-[selection-start]/day:text-accent-foreground dark:group-hover/day:bg-white/5 dark:group-data-[disabled]/day:text-zinc-500"
                                                    >
                                                        <span class="relative">
                                                            {{ dayValue }}
                                                            <span
                                                                class="absolute inset-x-0 bottom-[-3px] hidden justify-center group-data-[today]/day:flex"
                                                            >
                                                                <span
                                                                    class="size-1 rounded-full bg-zinc-800 group-data-[selection-end]/day:bg-accent-foreground group-data-[selection-start]/day:bg-accent-foreground dark:bg-white"
                                                                />
                                                            </span>
                                                        </span>
                                                    </span>
                                                </RangeCalendarCellTrigger>
                                            </RangeCalendarCell>
                                        </RangeCalendarGridRow>
                                    </RangeCalendarGridBody>
                                </RangeCalendarGrid>
                            </div>
                        </div>
                    </RangeCalendarRoot>

                    <div v-if="presetList.length" class="block px-4 pb-4 sm:hidden">
                        <select
                            class="block h-10 w-full appearance-none rounded-lg border border-zinc-200 border-b-zinc-300/80 bg-white ps-3 pe-10 text-sm text-zinc-700 shadow-2xs dark:border-white/10 dark:bg-white/10 dark:text-white"
                            :value="activePreset ?? ''"
                            aria-label="Choose predefined range"
                            @change="choosePreset"
                        >
                            <option value="" disabled>Choose predefined range...</option>
                            <option v-for="preset in presetList" :key="preset.name" :value="preset.name">
                                {{ preset.label }}
                            </option>
                        </select>
                    </div>
                </div>
            </PopoverContent>
        </PopoverPortal>
    </PopoverRoot>
</template>
