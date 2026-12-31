<script setup lang="ts">
import {
    ListboxContent,
    ListboxItem,
    ListboxItemIndicator,
    ListboxRoot,
    PopoverContent,
    PopoverPortal,
    PopoverRoot,
    PopoverTrigger,
} from 'reka-ui';
import { computed, ref, useAttrs, useTemplateRef } from 'vue';
import { cn } from '@/lib/cn';
import { useField } from '@/lib/field';
import { pickerTrigger } from './calendar';
import Description from './Description.vue';
import Field from './Field.vue';
import FieldError from './FieldError.vue';
import Icon from './Icon.vue';
import Label from './Label.vue';
import { useClock } from '@/lib/clock';

const clock = useClock();

defineOptions({ inheritAttrs: false });

const props = withDefaults(
    defineProps<{
        label?: string;
        description?: string;
        badge?: string;
        error?: string;
        placeholder?: string;
        interval?: number;
        min?: string;
        max?: string;
        start?: string;
        taken?: string[];
        size?: 'base' | 'sm';
        clearable?: boolean;
        disabled?: boolean;
        class?: string;
    }>(),
    { placeholder: 'Select a time', interval: 30, size: 'base', taken: () => [] },
);

const model = defineModel<string | null>({ default: null });

const attrs = useAttrs();

const { id, errorId, invalid: hasError, describedBy } = useField(() => props.error);

const name = computed(() => props.label ?? (attrs['aria-label'] as string | undefined));

const invalid = computed(() => hasError.value || attrs['aria-invalid'] === 'true');

const open = ref(false);

const list = useTemplateRef<InstanceType<typeof ListboxContent>>('list');

const listbox = useTemplateRef<{ highlightItem: (value: string) => void }>('listbox');

function minutes(value: string): number {
    const [hours, mins] = value.split(':').map(Number);

    return hours * 60 + mins;
}

const selected = computed(() => (model.value ? model.value.slice(0, 5) : null));

const options = computed(() => {
    const from = props.min ? minutes(props.min) : 0;
    const until = props.max ? minutes(props.max) : 24 * 60 - 1;
    const step = Math.max(1, props.interval);
    const values: string[] = [];

    for (let total = from; total <= until; total += step) {
        values.push(`${String(Math.floor(total / 60)).padStart(2, '0')}:${String(total % 60).padStart(2, '0')}`);
    }

    if (selected.value && !values.includes(selected.value)) {
        values.push(selected.value);
        values.sort();
    }

    return values.map((value) => ({
        value,
        label: clock.timeOfDay(value),
        taken: props.taken.includes(value),
    }));
});

const display = computed(() => (selected.value ? clock.timeOfDay(selected.value) : null));

function firstShown(): string | undefined {
    const now = new Date();
    const current = props.start ? minutes(props.start) : now.getHours() * 60 + now.getMinutes();

    const free = options.value.filter((option) => !option.taken);

    return free.find((option) => minutes(option.value) >= current)?.value ?? free.at(-1)?.value;
}

function onOpen(value: boolean) {
    open.value = value;
}

function focusSelected(event: Event) {
    event.preventDefault();

    const target = selected.value ?? firstShown();
    const element = list.value?.$el as HTMLElement | undefined;
    const item = element?.querySelector<HTMLElement>(`[data-value="${target}"]`);

    item?.scrollIntoView({ block: selected.value || !props.start ? 'center' : 'start' });

    if (target) {
        requestAnimationFrame(() => listbox.value?.highlightItem(target));
    }
}

function select(value: unknown) {
    if (typeof value === 'string') {
        model.value = value;
        open.value = false;
    }
}

function clear() {
    model.value = null;
}
</script>

<template>
    <Field :class="props.class">
        <Label v-if="label" :for="id" :badge="badge">{{ label }}</Label>
        <Description v-if="description">{{ description }}</Description>

        <PopoverRoot :open="open" @update:open="onOpen">
            <PopoverTrigger as-child>
                <button
                    :id="id"
                    v-bind="$attrs"
                    type="button"
                    :class="pickerTrigger(size, invalid)"
                    :disabled="disabled"
                    :aria-label="[name, display ?? placeholder].filter(Boolean).join(', ')"
                    :aria-invalid="invalid ? 'true' : undefined"
                    :aria-describedby="describedBy ?? ($attrs['aria-describedby'] as string | undefined)"
                >
                    <Icon
                        name="clock"
                        variant="mini"
                        :class="
                            disabled ? 'me-2 text-zinc-200 dark:text-white/40' : 'me-2 text-zinc-300 dark:text-white/60'
                        "
                    />
                    <span
                        v-if="display"
                        class="flex-1 truncate text-start text-zinc-700 tabular-nums dark:text-white"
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
                        aria-label="Clear time"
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
                                : 'ms-2 -me-1 text-zinc-300 group-hover/date-picker:text-zinc-800 dark:text-white/60 dark:group-hover/date-picker:text-white'
                        "
                    />
                </button>
            </PopoverTrigger>
            <PopoverPortal>
                <PopoverContent
                    align="start"
                    :side-offset="6"
                    :collision-padding="8"
                    class="z-50 outline-hidden"
                    @open-auto-focus="focusSelected"
                >
                    <ListboxRoot
                        ref="listbox"
                        :model-value="selected ?? undefined"
                        highlight-on-hover
                        @update:model-value="select"
                    >
                        <ListboxContent
                            ref="list"
                            :aria-label="name"
                            class="max-h-[20rem] min-w-[max(12rem,var(--reka-popover-trigger-width))] scroll-py-[.3125rem] overflow-y-auto overscroll-y-none rounded-lg border border-zinc-200 bg-white p-[.3125rem] shadow-xs outline-hidden dark:border-zinc-600 dark:bg-zinc-700"
                        >
                            <ListboxItem
                                v-for="option in options"
                                :key="option.value"
                                :value="option.value"
                                :data-value="option.value"
                                :disabled="option.taken"
                                class="flex w-full items-center justify-start gap-2 rounded-lg px-1 py-1.5 text-sm text-zinc-800 outline-hidden select-none data-[disabled]:pointer-events-none data-[disabled]:text-zinc-400 data-[highlighted]:bg-zinc-100 dark:text-white dark:data-[highlighted]:bg-zinc-600"
                            >
                                <span class="w-6 shrink-0">
                                    <ListboxItemIndicator>
                                        <Icon name="check" variant="mini" />
                                    </ListboxItemIndicator>
                                </span>
                                <span dir="ltr" class="tabular-nums">{{ option.label }}</span>
                                <span v-if="option.taken" class="ms-auto pe-2">Taken</span>
                            </ListboxItem>
                        </ListboxContent>
                    </ListboxRoot>
                </PopoverContent>
            </PopoverPortal>
        </PopoverRoot>

        <FieldError :id="errorId" :message="error" />
    </Field>
</template>
