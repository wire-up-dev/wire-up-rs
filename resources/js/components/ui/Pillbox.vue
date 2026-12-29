<script setup lang="ts">
import {
    ComboboxAnchor,
    ComboboxContent,
    ComboboxEmpty,
    ComboboxInput,
    ComboboxItem,
    ComboboxPortal,
    ComboboxRoot,
    ComboboxTrigger,
    ComboboxViewport,
    TagsInputInput,
    TagsInputItem,
    TagsInputItemDelete,
    TagsInputItemText,
    TagsInputRoot,
} from 'reka-ui';
import { computed, provide, reactive, ref, useAttrs, watch } from 'vue';
import { cn } from '@/lib/cn';
import { useField } from '@/lib/field';
import Description from './Description.vue';
import Field from './Field.vue';
import FieldError from './FieldError.vue';
import Icon from './Icon.vue';
import Label from './Label.vue';
import { selectRegistryKey, type SelectValue } from './select';

defineOptions({ inheritAttrs: false });

const props = withDefaults(
    defineProps<{
        variant?: 'default' | 'combobox';
        label?: string;
        description?: string;
        badge?: string;
        error?: string;
        placeholder?: string;
        empty?: string;
        max?: number;
        creatable?: boolean;
        disabled?: boolean;
        class?: string;
    }>(),
    { variant: 'default', empty: 'No results found' },
);

const model = defineModel<SelectValue[]>({ default: () => [] });

const attrs = useAttrs();
const { id, labelId, errorId, invalid, describedBy, outerLabel } = useField(() => props.error);
const listLabel = computed(() => attrs['aria-label'] as string | undefined);
const listLabelledBy = computed(() => (!listLabel.value && (props.label || outerLabel) ? labelId : undefined));

const search = ref('');

const labels = reactive(new Map<SelectValue, string>());

provide(selectRegistryKey, {
    variant: 'listbox',
    indicator: 'check',
    labels,
    register: (value, label) => labels.set(value, label),
    unregister: (value) => labels.delete(value),
});

function display(value: SelectValue): string {
    return labels.get(value) ?? String(value);
}

function known(text: string): SelectValue | undefined {
    return [...labels.keys(), ...model.value].find((value) => display(value).toLowerCase() === text.toLowerCase());
}

const typed = computed(() => search.value.trim());
const addable = computed(() => props.creatable && typed.value !== '' && known(typed.value) === undefined);

watch(
    () => model.value.length,
    (now, before) => {
        if (now > before) {
            search.value = '';
        }
    },
);

function toValue(text: string): SelectValue {
    return known(text.trim()) ?? text.trim();
}

function keepToList(event: KeyboardEvent): void {
    if (!props.creatable && typed.value !== '') {
        event.preventDefault();
    }
}
</script>

<template>
    <Field :class="props.class">
        <Label v-if="label" :id="labelId" :for="id" :badge="badge">{{ label }}</Label>
        <Description v-if="description">{{ description }}</Description>
        <ComboboxRoot
            v-model="model as never"
            multiple
            :disabled="disabled"
            :unmount-on-hide="false"
            :reset-search-term-on-select="true"
            open-on-focus
            open-on-click
            class="group/pillbox relative"
        >
            <ComboboxAnchor as-child>
                <TagsInputRoot
                    v-model="model as never"
                    :display-value="display as never"
                    :max="max"
                    :disabled="disabled"
                    :add-on-blur="false"
                    :delimiter="creatable ? ',' : ''"
                    :convert-value="toValue as never"
                    :class="
                        cn(
                            'flex min-h-10 w-full cursor-text items-center rounded-lg border border-zinc-200 border-b-zinc-300/80 bg-white py-[calc(0.5rem-1px)] ps-[calc(0.5rem-1px)] pe-3 text-base shadow-xs sm:text-sm dark:border-white/10 dark:bg-white/10',
                            'has-focus-visible:outline-default',
                            invalid && 'border-red-500 dark:border-red-500',
                            disabled && 'opacity-75 shadow-none',
                        )
                    "
                >
                    <div class="flex min-w-0 flex-1 flex-wrap items-center gap-1.5">
                        <TagsInputItem
                            v-for="value in model"
                            :key="String(value)"
                            :value="value"
                            class="inline-flex h-6 items-center gap-1 rounded-md bg-zinc-800/10 pr-1 pl-2 text-xs font-medium text-zinc-700 data-[state=active]:ring-2 data-[state=active]:ring-accent dark:bg-white/15 dark:text-white"
                        >
                            <TagsInputItemText />
                            <TagsInputItemDelete
                                class="relative rounded p-0.5 touch-target text-zinc-500 hover:bg-zinc-800/10 hover:text-zinc-800 dark:hover:bg-white/15 dark:hover:text-white"
                            >
                                <Icon name="x-mark" variant="micro" />
                            </TagsInputItemDelete>
                        </TagsInputItem>
                        <ComboboxInput v-model="search" as-child>
                            <TagsInputInput
                                v-bind="$attrs"
                                :aria-invalid="invalid ? 'true' : undefined"
                                :aria-describedby="describedBy"
                                :id="id"
                                :placeholder="model.length ? '' : placeholder"
                                @keydown.enter="keepToList"
                                class="ms-1 h-6 min-w-12 flex-1 bg-transparent text-zinc-800 placeholder:text-zinc-500 dark:placeholder:text-white/68 focus:outline-hidden dark:text-white"
                            />
                        </ComboboxInput>
                    </div>
                    <ComboboxTrigger
                        tabindex="-1"
                        class="relative -my-1 -me-2 inline-flex size-8 touch-target shrink-0 items-center justify-center self-start rounded-md text-zinc-400/75 group-hover/pillbox:text-zinc-800 hover:bg-zinc-800/5 dark:text-white/60 dark:group-hover/pillbox:text-white dark:hover:bg-white/15"
                        aria-label="Show options"
                    >
                        <Icon name="chevron-up-down" variant="mini" />
                    </ComboboxTrigger>
                </TagsInputRoot>
            </ComboboxAnchor>
            <ComboboxPortal>
                <ComboboxContent
                    position="popper"
                    aria-live="off"
                    :aria-labelledby="listLabelledBy"
                    :aria-label="listLabel"
                    :side-offset="6"
                    class="z-50 min-w-[var(--reka-popper-anchor-width)] rounded-lg border border-zinc-200 bg-white shadow-xs dark:border-zinc-600 dark:bg-zinc-700"
                >
                    <ComboboxViewport class="max-h-80 overflow-y-auto p-[.3125rem]">
                        <slot />
                        <ComboboxItem
                            v-if="addable"
                            :key="typed"
                            :value="typed"
                            class="relative flex cursor-default items-center gap-2 rounded-md py-1.5 pr-2 pl-8 text-sm text-zinc-800 outline-hidden select-none data-[highlighted]:bg-zinc-800/5 pointer-coarse:py-2.5 dark:text-white dark:data-[highlighted]:bg-white/10"
                        >
                            <Icon name="plus" variant="micro" class="absolute left-2" />
                            <span class="truncate">Add “{{ typed }}”</span>
                        </ComboboxItem>
                        <ComboboxEmpty
                            v-else
                            class="block w-full rounded-md px-2 py-1.5 text-start text-sm font-medium text-zinc-500 dark:text-zinc-300"
                            >{{ empty }}</ComboboxEmpty
                        >
                    </ComboboxViewport>
                </ComboboxContent>
            </ComboboxPortal>
        </ComboboxRoot>
        <FieldError :id="errorId" :message="error" />
    </Field>
</template>
