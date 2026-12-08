<script setup lang="ts">
import { CheckboxIndicator, CheckboxRoot } from 'reka-ui';
import { computed, useId } from 'vue';
import { cn } from '@/lib/cn';
import Description from './Description.vue';
import Icon from './Icon.vue';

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
    <div :class="cn('flex items-start gap-3', props.class)">
        <CheckboxRoot
            :id="id"
            :model-value="checked"
            :disabled="disabled"
            :class="
                cn(
                    'mt-0.5 flex size-5 shrink-0 items-center justify-center rounded-md border border-zinc-300 bg-white shadow-xs dark:border-white/10 dark:bg-white/10',
                    'data-[state=checked]:border-accent data-[state=checked]:bg-accent data-[state=checked]:text-accent-foreground data-[state=indeterminate]:border-accent data-[state=indeterminate]:bg-accent data-[state=indeterminate]:text-accent-foreground',
                    'focus-visible:ring-2 focus-visible:ring-accent focus-visible:ring-offset-2 focus-visible:ring-offset-accent-foreground focus:outline-hidden disabled:opacity-75',
                )
            "
            @update:model-value="update"
        >
            <CheckboxIndicator>
                <Icon v-if="checked === 'indeterminate'" name="minus" variant="micro" />
                <Icon v-else name="check" variant="micro" />
            </CheckboxIndicator>
        </CheckboxRoot>
        <div v-if="label || description" class="grid gap-1">
            <label
                v-if="label"
                :for="id"
                class="text-sm leading-5 font-medium text-zinc-800 select-none dark:text-white"
                >{{ label }}</label
            >
            <Description v-if="description">{{ description }}</Description>
        </div>
    </div>
</template>
