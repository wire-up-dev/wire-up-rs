<script setup lang="ts">
import { ComboboxItem, ComboboxItemIndicator } from 'reka-ui';
import { inject, onBeforeUnmount, onMounted, useTemplateRef } from 'vue';
import { cn } from '@/lib/cn';
import Icon from './Icon.vue';
import type { IconName } from './icons';
import { selectRegistryKey, type SelectValue } from './select';

const props = defineProps<{
    value: SelectValue;
    label?: string;
    icon?: IconName;
    disabled?: boolean;
}>();

const registry = inject(selectRegistryKey, null);

const text = useTemplateRef<HTMLElement>('text');

onMounted(() => registry?.register(props.value, props.label ?? text.value?.textContent?.trim() ?? String(props.value)));
onBeforeUnmount(() => registry?.unregister(props.value));
</script>

<template>
    <option v-if="!registry || registry.variant === 'default'" :value="value" :disabled="disabled">
        <slot>{{ label ?? value }}</slot>
    </option>
    <ComboboxItem
        v-else
        :value="value"
        :text-value="label"
        :disabled="disabled"
        :class="
            cn(
                'group relative flex cursor-default items-center gap-2 rounded-md py-1.5 pointer-coarse:py-2.5 pr-2 pl-8 text-sm text-zinc-800 select-none outline-hidden data-[highlighted]:bg-zinc-800/5 data-[disabled]:opacity-50 dark:text-white dark:data-[highlighted]:bg-white/10',
            )
        "
    >
        <span class="absolute left-2 inline-flex size-4 items-center justify-center">
            <template v-if="registry.indicator === 'checkbox'">
                <span
                    class="flex size-4 items-center justify-center rounded border border-zinc-500/80 bg-white text-accent-foreground group-data-[state=checked]:border-accent group-data-[state=checked]:bg-accent dark:border-white/45 dark:bg-white/10"
                >
                    <ComboboxItemIndicator><Icon name="check" variant="micro" /></ComboboxItemIndicator>
                </span>
            </template>
            <ComboboxItemIndicator v-else><Icon name="check" variant="micro" /></ComboboxItemIndicator>
        </span>
        <Icon v-if="icon" :name="icon" variant="mini" class="shrink-0 text-zinc-400" />
        <span ref="text" class="truncate"><slot>{{ label ?? value }}</slot></span>
    </ComboboxItem>
</template>
