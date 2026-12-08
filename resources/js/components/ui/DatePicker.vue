<script setup lang="ts">
import type { DateValue } from '@internationalized/date';
import {
    DatePickerCalendar,
    DatePickerCell,
    DatePickerCellTrigger,
    DatePickerContent,
    DatePickerField,
    DatePickerGrid,
    DatePickerGridBody,
    DatePickerGridHead,
    DatePickerGridRow,
    DatePickerHeadCell,
    DatePickerInput,
    DatePickerRoot,
    DatePickerTrigger,
    DateRangePickerCalendar,
    DateRangePickerCell,
    DateRangePickerCellTrigger,
    DateRangePickerContent,
    DateRangePickerField,
    DateRangePickerGrid,
    DateRangePickerGridBody,
    DateRangePickerGridHead,
    DateRangePickerGridRow,
    DateRangePickerHeadCell,
    DateRangePickerInput,
    DateRangePickerRoot,
    DateRangePickerTrigger,
    type DateRange,
} from 'reka-ui';
import { computed, ref, shallowRef, useId } from 'vue';
import { cn } from '@/lib/cn';
import { calendarCell, calendarDay, calendarHeadCell, calendarPopover } from './calendar';
import CalendarMonth from './CalendarMonth.vue';
import { type DateRangeStrings, presets as buildPresets, toDateString, toDateValue, todayValue } from './date';
import Description from './Description.vue';
import Field from './Field.vue';
import FieldError from './FieldError.vue';
import Icon from './Icon.vue';
import Label from './Label.vue';

defineOptions({ inheritAttrs: false });

const props = withDefaults(
    defineProps<{
        mode?: 'single' | 'range';
        label?: string;
        description?: string;
        badge?: string;
        error?: string;
        min?: string;
        max?: string;
        presets?: string;
        selectableHeader?: boolean;
        withToday?: boolean;
        clearable?: boolean;
        months?: number;
        locale?: string;
        size?: 'base' | 'sm';
        disabled?: boolean;
        class?: string;
    }>(),
    { mode: 'single', size: 'base', months: 1 },
);

const model = defineModel<string | DateRangeStrings | null>({ default: null });

const id = useId();

const single = computed({
    get: () => (typeof model.value === 'string' ? toDateValue(model.value) : undefined),
    set: (next: DateValue | undefined) => {
        model.value = toDateString(next);
    },
});

const range = computed({
    get: (): DateRange => {
        const current = model.value && typeof model.value === 'object' ? model.value : null;

        return { start: toDateValue(current?.start), end: toDateValue(current?.end) };
    },
    set: (next: DateRange | null) => {
        model.value = next?.start && next.end ? { start: next.start.toString(), end: next.end.toString() } : null;
    },
});

const placeholder = shallowRef<DateValue>(
    (typeof model.value === 'string' ? toDateValue(model.value) : toDateValue(model.value?.start)) ?? todayValue(),
);

const presetList = computed(() =>
    props.presets ? buildPresets(props.presets, props.locale ?? navigator.language) : [],
);

const activePreset = computed(() => {
    const current = model.value && typeof model.value === 'object' ? model.value : null;

    return presetList.value.find((preset) => {
        const value = preset.range();

        return current?.start === value.start && current?.end === value.end;
    })?.name;
});

function applyPreset(value: DateRangeStrings) {
    model.value = value;
    placeholder.value = toDateValue(value.start) ?? todayValue();
}

function setToday() {
    const now = todayValue();

    if (props.mode === 'range') {
        model.value = { start: now.toString(), end: now.toString() };
    } else {
        model.value = now.toString();
    }

    placeholder.value = now;
}

const hasValue = computed(() => (typeof model.value === 'string' ? model.value !== '' : Boolean(model.value?.start)));

function clear() {
    model.value = null;
}

function heading(value: DateValue): string {
    return value.toDate('UTC').toLocaleDateString(props.locale, { month: 'long', year: 'numeric' });
}

const monthHeading = computed(() =>
    props.months > 1
        ? `${heading(placeholder.value)} – ${heading(placeholder.value.add({ months: props.months - 1 }))}`
        : heading(placeholder.value),
);

const sizes = { base: 'h-10 text-base sm:text-sm', sm: 'h-8 text-sm' };

const field = computed(() =>
    cn(
        'flex w-full items-center gap-0.5 rounded-lg border border-zinc-200 border-b-zinc-300/80 bg-white pl-3 text-zinc-700 shadow-xs select-none dark:border-white/10 dark:bg-white/10 dark:text-zinc-300',
        'focus-within:ring-2 focus-within:ring-accent focus-within:ring-offset-2 focus-within:ring-offset-accent-foreground',
        'data-[disabled]:opacity-75 data-[disabled]:shadow-none',
        props.error && 'border-red-500 dark:border-red-500',
        sizes[props.size],
    ),
);

const segment =
    'rounded px-0.5 tabular-nums outline-hidden focus:bg-accent/10 data-[placeholder]:text-zinc-400 data-[invalid]:text-red-600';
const trigger =
    'ml-auto inline-flex h-full items-center px-2.5 text-zinc-400 hover:text-zinc-800 outline-hidden dark:hover:text-white';
const footerButton =
    'rounded-md px-2 py-1 text-sm text-zinc-500 hover:bg-zinc-800/5 hover:text-zinc-800 dark:text-zinc-400 dark:hover:bg-white/10 dark:hover:text-white';
</script>

<template>
    <Field :class="props.class">
        <Label v-if="label" :for="id" :badge="badge">{{ label }}</Label>
        <Description v-if="description">{{ description }}</Description>

        <DatePickerRoot
            v-if="mode === 'single'"
            :id="id"
            v-model="single as never"
            v-model:placeholder="placeholder"
            :min-value="toDateValue(min)"
            :max-value="toDateValue(max)"
            :locale="locale"
            :disabled="disabled"
            :number-of-months="months"
            :week-starts-on="1"
            fixed-weeks
        >
            <DatePickerField v-slot="{ segments }" :class="field">
                <template v-for="item in segments" :key="item.part">
                    <DatePickerInput v-if="item.part === 'literal'" :part="item.part" class="text-zinc-400">{{
                        item.value
                    }}</DatePickerInput>
                    <DatePickerInput v-else :part="item.part" :class="segment">{{ item.value }}</DatePickerInput>
                </template>
                <button
                    v-if="clearable && hasValue && !disabled"
                    type="button"
                    class="ml-auto p-1 text-zinc-400 hover:text-zinc-800 dark:hover:text-white"
                    aria-label="Clear"
                    @click="clear"
                >
                    <Icon name="x-mark" variant="micro" />
                </button>
                <DatePickerTrigger :class="cn(trigger, clearable && hasValue && 'ml-0')" aria-label="Open calendar">
                    <Icon name="calendar" variant="mini" />
                </DatePickerTrigger>
            </DatePickerField>
            <DatePickerContent :side-offset="6" align="start" :class="calendarPopover">
                <DatePickerCalendar v-slot="{ weekDays, grid }" class="grid gap-2">
                    <CalendarMonth
                        :heading="monthHeading"
                        :selectable-header="selectableHeader"
                        :placeholder="placeholder"
                        @prev="placeholder = placeholder.subtract({ months: 1 })"
                        @next="placeholder = placeholder.add({ months: 1 })"
                        @month="(month) => (placeholder = placeholder.set({ month }))"
                        @year="(year) => (placeholder = placeholder.set({ year }))"
                    />
                    <div class="flex gap-4">
                        <DatePickerGrid
                            v-for="month in grid"
                            :key="month.value.toString()"
                            class="border-separate border-spacing-0.5"
                        >
                            <DatePickerGridHead>
                                <DatePickerGridRow>
                                    <DatePickerHeadCell v-for="day in weekDays" :key="day" :class="calendarHeadCell">{{
                                        day
                                    }}</DatePickerHeadCell>
                                </DatePickerGridRow>
                            </DatePickerGridHead>
                            <DatePickerGridBody>
                                <DatePickerGridRow v-for="(week, index) in month.rows" :key="index">
                                    <DatePickerCell
                                        v-for="day in week"
                                        :key="day.toString()"
                                        :date="day"
                                        :class="calendarCell"
                                    >
                                        <DatePickerCellTrigger :day="day" :month="month.value" :class="calendarDay" />
                                    </DatePickerCell>
                                </DatePickerGridRow>
                            </DatePickerGridBody>
                        </DatePickerGrid>
                    </div>
                    <div
                        v-if="withToday || clearable"
                        class="flex items-center justify-between border-t border-zinc-200 pt-2 dark:border-white/10"
                    >
                        <button v-if="withToday" type="button" :class="footerButton" @click="setToday">Today</button>
                        <span v-else />
                        <button v-if="clearable" type="button" :class="footerButton" @click="clear">Clear</button>
                    </div>
                </DatePickerCalendar>
            </DatePickerContent>
        </DatePickerRoot>

        <DateRangePickerRoot
            v-else
            :id="id"
            v-model="range as never"
            v-model:placeholder="placeholder"
            :min-value="toDateValue(min)"
            :max-value="toDateValue(max)"
            :locale="locale"
            :disabled="disabled"
            :number-of-months="months"
            :week-starts-on="1"
            fixed-weeks
        >
            <DateRangePickerField v-slot="{ segments }" :class="field">
                <template v-for="item in segments.start" :key="`start-${item.part}`">
                    <DateRangePickerInput
                        v-if="item.part === 'literal'"
                        :part="item.part"
                        type="start"
                        class="text-zinc-400"
                        >{{ item.value }}</DateRangePickerInput
                    >
                    <DateRangePickerInput v-else :part="item.part" type="start" :class="segment">{{
                        item.value
                    }}</DateRangePickerInput>
                </template>
                <span class="px-1.5 text-zinc-400">–</span>
                <template v-for="item in segments.end" :key="`end-${item.part}`">
                    <DateRangePickerInput
                        v-if="item.part === 'literal'"
                        :part="item.part"
                        type="end"
                        class="text-zinc-400"
                        >{{ item.value }}</DateRangePickerInput
                    >
                    <DateRangePickerInput v-else :part="item.part" type="end" :class="segment">{{
                        item.value
                    }}</DateRangePickerInput>
                </template>
                <button
                    v-if="clearable && hasValue && !disabled"
                    type="button"
                    class="ml-auto p-1 text-zinc-400 hover:text-zinc-800 dark:hover:text-white"
                    aria-label="Clear"
                    @click="clear"
                >
                    <Icon name="x-mark" variant="micro" />
                </button>
                <DateRangePickerTrigger
                    :class="cn(trigger, clearable && hasValue && 'ml-0')"
                    aria-label="Open calendar"
                >
                    <Icon name="calendar" variant="mini" />
                </DateRangePickerTrigger>
            </DateRangePickerField>
            <DateRangePickerContent :side-offset="6" align="start" :class="cn(calendarPopover, 'flex gap-3')">
                <div
                    v-if="presetList.length"
                    class="grid content-start gap-0.5 border-r border-zinc-200 pr-3 dark:border-white/10"
                >
                    <button
                        v-for="preset in presetList"
                        :key="preset.name"
                        type="button"
                        :class="
                            cn(
                                'rounded-md px-2 py-1 text-left text-sm whitespace-nowrap text-zinc-600 hover:bg-zinc-800/5 dark:text-zinc-300 dark:hover:bg-white/10',
                                activePreset === preset.name &&
                                    'bg-zinc-800/5 font-medium text-zinc-800 dark:bg-white/10 dark:text-white',
                            )
                        "
                        @click="applyPreset(preset.range())"
                    >
                        {{ preset.label }}
                    </button>
                </div>
                <DateRangePickerCalendar v-slot="{ weekDays, grid }" class="grid gap-2">
                    <CalendarMonth
                        :heading="monthHeading"
                        :selectable-header="selectableHeader"
                        :placeholder="placeholder"
                        @prev="placeholder = placeholder.subtract({ months: 1 })"
                        @next="placeholder = placeholder.add({ months: 1 })"
                        @month="(month) => (placeholder = placeholder.set({ month }))"
                        @year="(year) => (placeholder = placeholder.set({ year }))"
                    />
                    <div class="flex gap-4">
                        <DateRangePickerGrid
                            v-for="month in grid"
                            :key="month.value.toString()"
                            class="border-separate border-spacing-0.5"
                        >
                            <DateRangePickerGridHead>
                                <DateRangePickerGridRow>
                                    <DateRangePickerHeadCell
                                        v-for="day in weekDays"
                                        :key="day"
                                        :class="calendarHeadCell"
                                        >{{ day }}</DateRangePickerHeadCell
                                    >
                                </DateRangePickerGridRow>
                            </DateRangePickerGridHead>
                            <DateRangePickerGridBody>
                                <DateRangePickerGridRow v-for="(week, index) in month.rows" :key="index">
                                    <DateRangePickerCell
                                        v-for="day in week"
                                        :key="day.toString()"
                                        :date="day"
                                        :class="calendarCell"
                                    >
                                        <DateRangePickerCellTrigger
                                            :day="day"
                                            :month="month.value"
                                            :class="calendarDay"
                                        />
                                    </DateRangePickerCell>
                                </DateRangePickerGridRow>
                            </DateRangePickerGridBody>
                        </DateRangePickerGrid>
                    </div>
                    <div
                        v-if="withToday || clearable"
                        class="flex items-center justify-between border-t border-zinc-200 pt-2 dark:border-white/10"
                    >
                        <button v-if="withToday" type="button" :class="footerButton" @click="setToday">Today</button>
                        <span v-else />
                        <button v-if="clearable" type="button" :class="footerButton" @click="clear">Clear</button>
                    </div>
                </DateRangePickerCalendar>
            </DateRangePickerContent>
        </DateRangePickerRoot>

        <FieldError :message="error" />
    </Field>
</template>
