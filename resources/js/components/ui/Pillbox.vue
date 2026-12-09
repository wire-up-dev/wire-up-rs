<script setup lang="ts">
import {
    ComboboxAnchor,
    ComboboxContent,
    ComboboxEmpty,
    ComboboxInput,
    ComboboxPortal,
    ComboboxRoot,
    ComboboxViewport,
    TagsInputInput,
    TagsInputItem,
    TagsInputItemDelete,
    TagsInputItemText,
    TagsInputRoot,
} from 'reka-ui';
import { provide, reactive, ref, useId } from 'vue';
import { cn } from '@/lib/cn';
import Description from './Description.vue';
import Field from './Field.vue';
import FieldError from './FieldError.vue';
import Icon from './Icon.vue';
import Label from './Label.vue';
import { selectRegistryKey, type SelectValue } from './select';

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
        disabled?: boolean;
        class?: string;
    }>(),
    { variant: 'default', empty: 'No results' },
);

const model = defineModel<SelectValue[]>({ default: () => [] });

const id = useId();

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
</script>

<template>
    <Field :class="props.class">
        <Label v-if="label" :for="id" :badge="badge">{{ label }}</Label>
        <Description v-if="description">{{ description }}</Description>
        <ComboboxRoot
            v-model="model as never"
            multiple
            :disabled="disabled"
            :unmount-on-hide="false"
            :reset-search-term-on-select="true"
            open-on-focus
            open-on-click
            class="relative"
        >
            <ComboboxAnchor as-child>
                <TagsInputRoot
                    v-model="model as never"
                    :display-value="display as never"
                    :max="max"
                    :disabled="disabled"
                    :add-on-blur="false"
                    @add-tag="search = ''"
                    :class="
                        cn(
                            'flex min-h-10 w-full flex-wrap items-center gap-1.5 rounded-lg border border-zinc-200 border-b-zinc-300/80 bg-white px-2 py-1.5 text-sm shadow-xs dark:border-white/10 dark:bg-white/10',
                            'focus-within:ring-2 focus-within:ring-accent focus-within:ring-offset-2 focus-within:ring-offset-accent-foreground',
                            error && 'border-red-500 dark:border-red-500',
                            disabled && 'opacity-75 shadow-none',
                        )
                    "
                >
                    <TagsInputItem
                        v-for="value in model"
                        :key="String(value)"
                        :value="value"
                        class="inline-flex h-6 items-center gap-1 rounded-md bg-zinc-800/10 pr-1 pl-2 text-xs font-medium text-zinc-700 data-[state=active]:ring-2 data-[state=active]:ring-accent dark:bg-white/15 dark:text-zinc-200"
                    >
                        <TagsInputItemText />
                        <TagsInputItemDelete
                            class="rounded p-0.5 text-zinc-500 hover:bg-zinc-800/10 hover:text-zinc-800 dark:hover:bg-white/15 dark:hover:text-white"
                        >
                            <Icon name="x-mark" variant="micro" />
                        </TagsInputItemDelete>
                    </TagsInputItem>
                    <ComboboxInput v-model="search" as-child>
                        <TagsInputInput
                            :id="id"
                            :placeholder="model.length ? '' : placeholder"
                            class="h-6 min-w-24 flex-1 bg-transparent text-sm text-zinc-800 placeholder:text-zinc-400 focus:outline-hidden dark:text-white"
                        />
                    </ComboboxInput>
                </TagsInputRoot>
            </ComboboxAnchor>
            <ComboboxPortal>
                <ComboboxContent
                    position="popper"
                    :side-offset="6"
                    class="z-50 min-w-[var(--reka-popper-anchor-width)] rounded-lg border border-zinc-200 bg-white shadow-lg dark:border-white/10 dark:bg-zinc-700"
                >
                    <ComboboxViewport class="max-h-64 overflow-y-auto p-1">
                        <slot />
                        <ComboboxEmpty class="px-2 py-1.5 text-sm text-zinc-500 dark:text-zinc-400">{{
                            empty
                        }}</ComboboxEmpty>
                    </ComboboxViewport>
                </ComboboxContent>
            </ComboboxPortal>
        </ComboboxRoot>
        <FieldError :message="error" />
    </Field>
</template>
