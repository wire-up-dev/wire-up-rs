<script setup lang="ts">
import {
    ComboboxAnchor,
    ComboboxContent,
    ComboboxEmpty,
    ComboboxInput,
    ComboboxPortal,
    ComboboxRoot,
    ComboboxTrigger,
    ComboboxViewport,
} from 'reka-ui';
import { computed, nextTick, provide, reactive, ref, useAttrs, useTemplateRef, watch } from 'vue';
import { cn } from '@/lib/cn';
import { useField } from '@/lib/field';
import Description from './Description.vue';
import Field from './Field.vue';
import FieldError from './FieldError.vue';
import Icon from './Icon.vue';
import Label from './Label.vue';
import { selectRegistryKey, type SelectValue, type SelectVariant } from './select';

defineOptions({ inheritAttrs: false });

const props = withDefaults(
    defineProps<{
        variant?: SelectVariant;
        label?: string;
        description?: string;
        badge?: string;
        error?: string;
        placeholder?: string;
        size?: 'base' | 'sm';
        searchable?: boolean;
        searchPlaceholder?: string;
        multiple?: boolean;
        clearable?: boolean;
        indicator?: 'check' | 'checkbox';
        empty?: string;
        disabled?: boolean;
        required?: boolean;
        class?: string;
    }>(),
    {
        variant: 'default',
        size: 'base',
        indicator: 'check',
        searchPlaceholder: 'Search…',
        empty: 'No results found',
    },
);

const model = defineModel<SelectValue | SelectValue[] | null>();

const attrs = useAttrs();
const { id, labelId, errorId, invalid, describedBy, outerLabel } = useField(() => props.error);
const labelledBy = computed(() => {
    const name = props.label || outerLabel ? labelId : attrs['aria-label'] ? id : '';

    return `${name} ${id}-value`.trim();
});

const listLabel = computed(() => attrs['aria-label'] as string | undefined);
const listLabelledBy = computed(() => (!listLabel.value && (props.label || outerLabel) ? labelId : undefined));

const labels = reactive(new Map<SelectValue, string>());

provide(selectRegistryKey, {
    variant: props.variant,
    indicator: props.indicator,
    labels,
    register: (value, label) => labels.set(value, label),
    unregister: (value) => labels.delete(value),
});

const selected = computed<SelectValue[]>(() => {
    const value = model.value;

    if (value === null || value === undefined || value === '') {
        return [];
    }

    return Array.isArray(value) ? value : [value];
});

const display = computed(() => selected.value.map((value) => labels.get(value) ?? String(value)).join(', '));

const open = ref(false);
const root = useTemplateRef<{ highlightSelected: () => Promise<void> }>('root');

watch(open, (now) => {
    if (now && !props.searchable) {
        requestAnimationFrame(() => void focusSelected());
    }
});

async function focusSelected() {
    await root.value?.highlightSelected();
    await nextTick();
    await root.value?.highlightSelected();
}

function leaveList() {
    document.getElementById(id)?.focus();
    open.value = false;
}

function openList(event: KeyboardEvent) {
    const trigger = event.currentTarget as HTMLElement;

    if (trigger.dataset.state === 'closed') {
        event.preventDefault();
        trigger.click();
    }
}

function clear() {
    model.value = props.multiple ? [] : null;
}

const sizes = { base: 'h-10 text-base sm:text-sm', sm: 'h-8 text-base sm:text-sm pointer-coarse:h-10' };

const control = computed(() =>
    cn(
        'w-full rounded-lg border border-zinc-200 border-b-zinc-300/80 bg-white pl-3 text-zinc-700 shadow-xs dark:border-white/10 dark:bg-white/10 dark:text-white',
        'disabled:opacity-75 disabled:shadow-none',
        invalid.value && 'border-red-500 dark:border-red-500',
        sizes[props.size],
    ),
);
</script>

<template>
    <Field :class="props.class">
        <Label v-if="label" :id="labelId" :for="id" :badge="badge">{{ label }}</Label>
        <Description v-if="description">{{ description }}</Description>

        <div v-if="variant === 'default'" class="group/select relative">
            <select
                v-bind="$attrs"
                :id="id"
                v-model="model"
                :disabled="disabled"
                :required="required"
                :aria-invalid="invalid ? 'true' : undefined"
                :aria-describedby="describedBy"
                :class="cn(control, 'appearance-none pr-10')"
            >
                <option v-if="placeholder" value="" disabled>{{ placeholder }}</option>
                <slot />
            </select>
            <Icon
                name="chevron-up-down"
                variant="mini"
                :class="
                    cn(
                        'pointer-events-none absolute top-1/2 right-3 -translate-y-1/2',
                        disabled
                            ? 'text-zinc-200 dark:text-white/40'
                            : 'text-zinc-400/75 group-hover/select:text-zinc-800 dark:text-white/60 dark:group-hover/select:text-white',
                    )
                "
            />
        </div>

        <ComboboxRoot
            v-else
            ref="root"
            v-model="model as never"
            v-model:open="open"
            :multiple="multiple"
            :disabled="disabled"
            :required="required"
            :ignore-filter="!searchable"
            :unmount-on-hide="false"
            :reset-search-term-on-select="!multiple"
            class="group/select relative"
        >
            <ComboboxAnchor as-child>
                <ComboboxTrigger
                    v-bind="$attrs"
                    :id="id"
                    tabindex="0"
                    :aria-labelledby="labelledBy"
                    :aria-invalid="invalid ? 'true' : undefined"
                    :aria-describedby="describedBy"
                    :class="
                        cn(
                            control,
                            'flex items-center gap-2 text-left',
                            clearable && selected.length ? 'pr-16' : 'pr-10',
                        )
                    "
                    @keydown.down.up="openList"
                >
                    <span v-if="selected.length" :id="`${id}-value`" class="flex-1 truncate">{{ display }}</span>
                    <span v-else :id="`${id}-value`" class="flex-1 truncate text-zinc-500 dark:text-white/68">{{
                        placeholder
                    }}</span>
                </ComboboxTrigger>
            </ComboboxAnchor>
            <Icon
                name="chevron-up-down"
                variant="mini"
                :class="
                    cn(
                        'pointer-events-none absolute top-1/2 right-3 -translate-y-1/2',
                        disabled
                            ? 'text-zinc-200 dark:text-white/40'
                            : 'text-zinc-400/75 group-hover/select:text-zinc-800 dark:text-white/60 dark:group-hover/select:text-white',
                    )
                "
            />
            <button
                v-if="clearable && selected.length && !disabled"
                type="button"
                class="absolute top-1/2 right-9 -translate-y-1/2 touch-target rounded-md p-0.5 text-zinc-400 hover:text-zinc-800 dark:hover:text-white"
                aria-label="Clear"
                @click.stop="clear"
            >
                <Icon name="x-mark" variant="micro" />
            </button>

            <ComboboxPortal>
                <ComboboxContent
                    position="popper"
                    aria-live="off"
                    :aria-labelledby="listLabelledBy"
                    :aria-label="listLabel"
                    :side-offset="6"
                    @keydown.tab="leaveList"
                    class="z-50 min-w-[var(--reka-popper-anchor-width)] rounded-lg border border-zinc-200 bg-white shadow-lg dark:border-white/10 dark:bg-zinc-700"
                >
                    <div
                        v-if="searchable"
                        class="flex items-center gap-2 border-b border-zinc-200 px-3 dark:border-white/10"
                    >
                        <Icon name="magnifying-glass" variant="micro" class="text-zinc-400" />
                        <ComboboxInput
                            :display-value="() => ''"
                            :placeholder="searchPlaceholder"
                            class="h-9 w-full bg-transparent text-base sm:text-sm text-zinc-800 placeholder:text-zinc-500 dark:placeholder:text-white/68 focus:outline-hidden dark:text-white"
                        />
                    </div>
                    <ComboboxViewport class="max-h-64 overflow-y-auto p-1">
                        <slot />
                        <ComboboxEmpty class="px-2 py-1.5 text-sm text-zinc-500 dark:text-zinc-300">{{
                            empty
                        }}</ComboboxEmpty>
                    </ComboboxViewport>
                </ComboboxContent>
            </ComboboxPortal>
        </ComboboxRoot>

        <FieldError :id="errorId" :message="error" />
    </Field>
</template>
