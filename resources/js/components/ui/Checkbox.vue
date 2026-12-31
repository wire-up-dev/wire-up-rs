<script setup lang="ts">
import { CheckboxIndicator, CheckboxRoot } from 'reka-ui';
import { computed, useAttrs, useId } from 'vue';
import { cn } from '@/lib/cn';
import Description from './Description.vue';
import Icon from './Icon.vue';

defineOptions({ inheritAttrs: false });

const props = defineProps<{
    value?: string | number;
    label?: string;
    description?: string;
    disabled?: boolean;
    indeterminate?: boolean;
    class?: string;
}>();

const model = defineModel<boolean | Array<string | number>>({ default: false });

const id = useId();
const attrs = useAttrs();
const wrapperAttrs = computed(() => {
    const { 'aria-label': _label, ...rest } = attrs;

    return rest;
});

const checked = computed<boolean | 'indeterminate'>(() => {
    if (props.indeterminate) {
        return 'indeterminate';
    }

    if (Array.isArray(model.value)) {
        return props.value !== undefined && model.value.includes(props.value);
    }

    return model.value;
});

function update(next: boolean | 'indeterminate') {
    if (Array.isArray(model.value)) {
        if (props.value === undefined) {
            return;
        }

        model.value = next === true ? [...model.value, props.value] : model.value.filter((v) => v !== props.value);

        return;
    }

    model.value = next === true;
}
</script>

<template>
    <div v-bind="wrapperAttrs" :class="cn('flex items-start gap-3', props.class)">
        <CheckboxRoot
            :id="id"
            :aria-label="attrs['aria-label'] as string | undefined"
            :model-value="checked"
            :disabled="disabled"
            :class="
                cn(
                    'relative mt-px flex size-[1.125rem] touch-target shrink-0 items-center justify-center rounded-[.3rem] border border-zinc-500/80 bg-white shadow-xs outline-offset-2 [print-color-adjust:exact] dark:border-white/45 dark:bg-white/10',
                    'data-[state=checked]:border-transparent data-[state=checked]:bg-accent data-[state=checked]:text-accent-foreground data-[state=checked]:shadow-none data-[state=indeterminate]:border-transparent data-[state=indeterminate]:bg-accent data-[state=indeterminate]:text-accent-foreground data-[state=indeterminate]:shadow-none',
                    'disabled:border-zinc-200 disabled:opacity-75 disabled:shadow-none data-[state=checked]:disabled:opacity-50 data-[state=indeterminate]:disabled:opacity-50 dark:disabled:border-white/5',
                )
            "
            @update:model-value="update"
        >
            <CheckboxIndicator>
                <Icon v-if="checked === 'indeterminate'" name="minus" variant="micro" />
                <Icon v-else name="check" variant="micro" />
            </CheckboxIndicator>
        </CheckboxRoot>
        <div v-if="label || description" class="grid gap-1.5">
            <label
                v-if="label"
                :for="id"
                :class="cn('text-sm font-medium', disabled && 'opacity-50')"
                class="inline-flex items-center text-zinc-800 select-none dark:text-white"
                >{{ label }}</label
            >
            <Description v-if="description">{{ description }}</Description>
        </div>
    </div>
</template>
