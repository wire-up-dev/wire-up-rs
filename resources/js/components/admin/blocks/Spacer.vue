<script setup lang="ts">
import { Radio, RadioGroup } from '@/components/ui';
import type { BlockFormProps } from './fields';

defineProps<BlockFormProps & { content: { size: string } }>();
</script>

<template>
    <div class="flex flex-col gap-6">
        <RadioGroup v-model="content.size" label="Spacer size" variant="segmented">
            <Radio value="small" label="Small" />
            <Radio value="medium" label="Medium" />
            <Radio value="large" label="Large" />
        </RadioGroup>
    </div>
</template>
