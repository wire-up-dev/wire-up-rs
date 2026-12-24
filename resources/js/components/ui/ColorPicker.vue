<script setup lang="ts">
import { PopoverAnchor, PopoverContent, PopoverPortal, PopoverRoot, PopoverTrigger } from 'reka-ui';
import { computed, ref, watch } from 'vue';
import { cn } from '@/lib/cn';
import { useField } from '@/lib/field';
import { defaultSwatches, normalizeHex, toSwatches, type Swatch } from './color';
import Description from './Description.vue';
import Field from './Field.vue';
import FieldError from './FieldError.vue';
import Icon from './Icon.vue';
import Label from './Label.vue';

const props = withDefaults(
    defineProps<{
        label?: string;
        description?: string;
        badge?: string;
        error?: string;
        placeholder?: string;
        swatches?: Array<string | Swatch> | false;
        size?: 'base' | 'sm' | 'xs';
        clearable?: boolean;
        copyable?: boolean;
        disabled?: boolean;
        class?: string;
    }>(),
    { placeholder: '#000000', size: 'base', swatches: () => defaultSwatches },
);

const model = defineModel<string | null>({ default: null });

const { id, errorId, invalid, describedBy, outerLabel } = useField(() => props.error);
const open = ref(false);
const draft = ref(model.value ?? '');
const copied = ref(false);

watch(model, (value) => (draft.value = value ?? ''));

const swatchList = computed(() => (props.swatches === false ? [] : toSwatches(props.swatches)));

const preview = computed(() => model.value ?? 'transparent');

function commitDraft() {
    if (draft.value.trim() === '') {
        model.value = null;

        return;
    }

    const hex = normalizeHex(draft.value);

    if (hex) {
        model.value = hex;
    }

    draft.value = model.value ?? '';
}

function select(value: string) {
    model.value = normalizeHex(value);
    open.value = false;
}

function clear() {
    model.value = null;
}

async function copy() {
    if (!model.value) {
        return;
    }

    await navigator.clipboard.writeText(model.value);
    copied.value = true;
    setTimeout(() => (copied.value = false), 1500);
}

const sizes = {
    base: { field: 'h-10 rounded-lg pl-[7px] text-base sm:text-sm', chip: 'size-6 rounded' },
    sm: { field: 'h-8 pointer-coarse:h-10 rounded-md pl-[5px] text-base sm:text-sm', chip: 'size-5 rounded' },
    xs: { field: 'h-6 rounded-md pl-[3px] text-xs', chip: 'size-[17px] rounded-[4px]' },
};

const hasTrailing = computed(() => props.clearable || props.copyable);
</script>

<template>
    <Field :class="props.class">
        <Label v-if="label" :for="id" :badge="badge">{{ label }}</Label>
        <Description v-if="description">{{ description }}</Description>
        <PopoverRoot v-model:open="open">
            <PopoverAnchor as-child>
                <div
                    :class="
                        cn(
                            'flex w-full items-center gap-2 border border-zinc-200 border-b-zinc-300/80 bg-white text-zinc-700 shadow-xs dark:border-white/10 dark:bg-white/10 dark:text-white',
                            'has-focus-visible:outline-default',
                            invalid && 'border-red-500 dark:border-red-500',
                            disabled && 'opacity-75 shadow-none',
                            hasTrailing ? 'pr-[3px]' : 'pr-3',
                            sizes[size].field,
                        )
                    "
                >
                    <PopoverTrigger as-child>
                        <button
                            type="button"
                            class="shrink-0 cursor-pointer disabled:cursor-default"
                            :disabled="disabled"
                            aria-label="Open color picker"
                        >
                            <span
                                :class="cn('block border border-black/10 dark:border-white/10', sizes[size].chip)"
                                :style="{ backgroundColor: preview }"
                            />
                        </button>
                    </PopoverTrigger>
                    <input
                        :id="id"
                        v-model="draft"
                        type="text"
                        size="1"
                        :placeholder="placeholder"
                        :disabled="disabled"
                        :aria-label="label || outerLabel ? undefined : 'Color'"
                        :aria-invalid="invalid ? 'true' : undefined"
                        :aria-describedby="describedBy"
                        class="min-w-0 flex-1 border-0 bg-transparent p-0 font-mono text-[length:inherit] leading-[inherit] text-zinc-700 placeholder:text-zinc-500 dark:placeholder:text-white/68 focus:outline-hidden dark:text-white"
                        @blur="commitDraft"
                        @keydown.enter.prevent="commitDraft"
                    />
                    <div v-if="hasTrailing" class="flex items-center gap-1 text-zinc-400">
                        <button
                            v-if="copyable"
                            type="button"
                            class="relative rounded p-1 touch-target hover:text-zinc-800 dark:hover:text-white"
                            aria-label="Copy"
                            @click="copy"
                        >
                            <Icon :name="copied ? 'check' : 'clipboard-document'" variant="mini" />
                        </button>
                        <button
                            v-if="clearable && model"
                            type="button"
                            class="relative rounded p-1 touch-target hover:text-zinc-800 dark:hover:text-white"
                            aria-label="Clear"
                            @click="clear"
                        >
                            <Icon name="x-mark" variant="mini" />
                        </button>
                    </div>
                </div>
            </PopoverAnchor>
            <PopoverPortal>
                <PopoverContent
                    align="start"
                    :side-offset="6"
                    class="z-50 w-64 rounded-lg border border-zinc-200 bg-white p-3 shadow-lg dark:border-white/10 dark:bg-zinc-700"
                >
                    <div class="grid gap-3">
                        <div
                            v-if="swatchList.length"
                            class="grid grid-cols-8 gap-1.5"
                            role="listbox"
                            aria-label="Color swatches"
                        >
                            <button
                                v-for="swatch in swatchList"
                                :key="swatch.value"
                                type="button"
                                role="option"
                                :aria-selected="model === swatch.value"
                                :aria-label="swatch.label"
                                :class="
                                    cn(
                                        'size-6 rounded border border-black/10 dark:border-white/10',
                                        model === swatch.value && 'ring-2 ring-accent ring-offset-1',
                                    )
                                "
                                :style="{ backgroundColor: swatch.value }"
                                @click="select(swatch.value)"
                            />
                        </div>
                        <label
                            class="flex h-8 cursor-pointer items-center pointer-coarse:h-10 gap-2 rounded-md border border-zinc-200 px-2 text-sm text-zinc-600 hover:bg-zinc-800/5 dark:border-white/10 dark:text-zinc-300 dark:hover:bg-white/10"
                        >
                            <span
                                class="size-5 rounded border border-black/10 dark:border-white/10"
                                :style="{ backgroundColor: preview }"
                            />
                            <span class="flex-1">Custom color</span>
                            <input
                                type="color"
                                class="size-0 opacity-0"
                                :value="model ?? '#000000'"
                                @input="model = normalizeHex(($event.target as HTMLInputElement).value)"
                            />
                        </label>
                    </div>
                </PopoverContent>
            </PopoverPortal>
        </PopoverRoot>
        <FieldError :id="errorId" :message="error" />
    </Field>
</template>
