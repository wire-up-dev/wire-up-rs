<script setup lang="ts">
import { ColorPicker, Radio, RadioGroup, Select, SelectOption } from '@/components/ui';
import type { BlockFormProps } from './fields';

defineProps<BlockFormProps & { content: { size: string; style: string; color: string | null; width: string } }>();
</script>

<template>
    <div class="flex flex-col gap-6">
        <RadioGroup v-model="content.size" label="Thickness" variant="segmented">
            <Radio value="thin" label="Thin" />
            <Radio value="medium" label="Medium" />
            <Radio value="thick" label="Thick" />
        </RadioGroup>

        <div class="grid gap-4 md:grid-cols-2">
            <Select v-model="content.style" label="Line style">
                <SelectOption value="solid" label="Solid" />
                <SelectOption value="fade-edges" label="Fade at both edges" />
                <SelectOption value="fade-right" label="Fade to the right" />
                <SelectOption value="fade-left" label="Fade to the left" />
                <SelectOption value="dotted" label="Dotted" />
                <SelectOption value="dashed" label="Dashed" />
            </Select>

            <ColorPicker v-model="content.color" clearable label="Line color" placeholder="Theme" />
        </div>

        <RadioGroup v-model="content.width" label="Width" variant="segmented">
            <Radio value="normal" label="Content width" />
            <Radio value="full" label="Full width" />
        </RadioGroup>
    </div>
</template>
