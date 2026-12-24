<script setup lang="ts">
import { computed, ref } from 'vue';
import { cn } from '@/lib/cn';
import { useField } from '@/lib/field';
import { withScheme } from '@/lib/url';
import Description from './Description.vue';
import Field from './Field.vue';
import FieldError from './FieldError.vue';
import Icon from './Icon.vue';
import Label from './Label.vue';
import type { IconName } from './icons';

defineOptions({ inheritAttrs: false });

const props = withDefaults(
    defineProps<{
        type?: string;
        label?: string;
        description?: string;
        badge?: string;
        error?: string;
        placeholder?: string;
        size?: 'base' | 'sm';
        icon?: IconName;
        viewable?: boolean;
        clearable?: boolean;
        copyable?: boolean;
        openable?: boolean;
        prefix?: string;
        suffix?: string;
        disabled?: boolean;
        readonly?: boolean;
        required?: boolean;
        class?: string;
    }>(),
    { type: 'text', size: 'base' },
);

const model = defineModel<string | number | null>();

const { id, errorId, invalid, describedBy } = useField(() => props.error);
const revealed = ref(false);
const copied = ref(false);

const effectiveType = computed(() => (props.viewable && revealed.value ? 'text' : props.type));

function open() {
    window.open(String(model.value ?? '').trim(), '_blank', 'noopener');
}

function completeAddress(event: Event) {
    const input = event.target as HTMLInputElement;

    if (props.type === 'url' && withScheme(input.value) !== input.value) {
        input.value = withScheme(input.value);
        model.value = input.value;
    }
}

const hasTrailing = computed(() => props.openable || props.viewable || props.clearable || props.copyable);

async function copy() {
    if (model.value === null || model.value === undefined) {
        return;
    }

    await navigator.clipboard.writeText(String(model.value));
    copied.value = true;
    setTimeout(() => (copied.value = false), 1500);
}

const padding = computed(() => ({
    ...(props.prefix ? { paddingLeft: `calc(${props.prefix.length}ch + 1.25rem)` } : {}),
    ...(props.suffix ? { paddingRight: `calc(${props.suffix.length}ch + 1.25rem)` } : {}),
}));

const sizes = {
    base: 'h-10 py-2 text-base sm:text-sm',
    sm: 'h-8 py-1.5 text-base sm:text-sm pointer-coarse:h-10',
};
</script>

<template>
    <Field v-if="label || description || error" :class="props.class">
        <Label v-if="label" :for="id" :badge="badge">{{ label }}</Label>
        <Description v-if="description">{{ description }}</Description>
        <div class="relative">
            <Icon
                v-if="icon"
                :name="icon"
                variant="mini"
                class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-zinc-400"
            />
            <span
                v-if="prefix"
                class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-sm text-zinc-500 dark:text-zinc-300"
                >{{ prefix }}</span
            >
            <span
                v-if="suffix"
                class="pointer-events-none absolute top-1/2 right-3 -translate-y-1/2 text-sm text-zinc-500 dark:text-zinc-300"
                >{{ suffix }}</span
            >
            <input
                v-bind="$attrs"
                :id="id"
                v-model="model"
                :type="effectiveType"
                @change="completeAddress"
                :placeholder="placeholder ?? (openable ? 'https://example.com' : undefined)"
                :disabled="disabled"
                :readonly="readonly"
                :required="required"
                :style="padding"
                :aria-invalid="invalid ? 'true' : undefined"
                :aria-describedby="describedBy"
                :class="
                    cn(
                        'w-full rounded-lg border border-zinc-200 border-b-zinc-300/80 bg-white px-3 text-zinc-700 shadow-xs placeholder:text-zinc-500 dark:placeholder:text-white/68 dark:border-white/10 dark:bg-white/10 dark:text-white',
                        'disabled:opacity-75 disabled:shadow-none',
                        invalid && 'border-red-500 dark:border-red-500',
                        sizes[size],
                        icon && 'pl-10',
                        hasTrailing && 'pr-10',
                    )
                "
            />
            <div
                v-if="hasTrailing"
                class="absolute top-1/2 right-2 flex -translate-y-1/2 items-center gap-1 text-zinc-400"
            >
                <button
                    v-if="viewable"
                    type="button"
                    class="relative rounded p-1 touch-target hover:text-zinc-800 dark:hover:text-white"
                    :aria-label="revealed ? 'Hide' : 'Show'"
                    @click="revealed = !revealed"
                >
                    <Icon :name="revealed ? 'eye-slash' : 'eye'" variant="mini" />
                </button>
                <button
                    v-if="openable"
                    type="button"
                    class="relative rounded p-1 touch-target hover:text-zinc-800 disabled:opacity-50 disabled:hover:text-zinc-400 dark:hover:text-white"
                    aria-label="Open in a new tab"
                    :disabled="!/^https?:\/\//i.test(String(model ?? '').trim())"
                    @click="open"
                >
                    <Icon name="arrow-up-right" variant="mini" />
                </button>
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
                    @click="model = ''"
                >
                    <Icon name="x-mark" variant="mini" />
                </button>
            </div>
        </div>
        <FieldError :id="errorId" :message="error" />
    </Field>
    <div v-else :class="cn('relative', props.class)">
        <Icon
            v-if="icon"
            :name="icon"
            variant="mini"
            class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-zinc-400"
        />
        <span
            v-if="prefix"
            class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-sm text-zinc-500 dark:text-zinc-300"
            >{{ prefix }}</span
        >
        <span
            v-if="suffix"
            class="pointer-events-none absolute top-1/2 right-3 -translate-y-1/2 text-sm text-zinc-500 dark:text-zinc-300"
            >{{ suffix }}</span
        >
        <input
            :aria-invalid="invalid ? 'true' : undefined"
            :aria-describedby="describedBy"
            v-bind="$attrs"
            :id="id"
            v-model="model"
            :type="effectiveType"
            @change="completeAddress"
            :placeholder="placeholder ?? (openable ? 'https://example.com' : undefined)"
            :disabled="disabled"
            :readonly="readonly"
            :required="required"
            :style="padding"
            :class="
                cn(
                    'w-full rounded-lg border border-zinc-200 border-b-zinc-300/80 bg-white px-3 text-zinc-700 shadow-xs placeholder:text-zinc-500 dark:placeholder:text-white/68 dark:border-white/10 dark:bg-white/10 dark:text-white',
                    'disabled:opacity-75 disabled:shadow-none',
                    'aria-invalid:border-red-500 dark:aria-invalid:border-red-500',
                    sizes[size],
                    icon && 'pl-10',
                    hasTrailing && 'pr-10',
                )
            "
        />
        <div v-if="hasTrailing" class="absolute top-1/2 right-2 flex -translate-y-1/2 items-center gap-1 text-zinc-400">
            <button
                v-if="viewable"
                type="button"
                class="relative rounded p-1 touch-target hover:text-zinc-800 dark:hover:text-white"
                :aria-label="revealed ? 'Hide' : 'Show'"
                @click="revealed = !revealed"
            >
                <Icon :name="revealed ? 'eye-slash' : 'eye'" variant="mini" />
            </button>
            <button
                v-if="openable"
                type="button"
                class="relative rounded p-1 touch-target hover:text-zinc-800 disabled:opacity-50 disabled:hover:text-zinc-400 dark:hover:text-white"
                aria-label="Open in a new tab"
                :disabled="!/^https?:\/\//i.test(String(model ?? '').trim())"
                @click="open"
            >
                <Icon name="arrow-up-right" variant="mini" />
            </button>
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
                @click="model = ''"
            >
                <Icon name="x-mark" variant="mini" />
            </button>
        </div>
    </div>
</template>
