<script setup lang="ts">
import { Button } from '@/components/ui';

defineProps<{ connected: boolean; test?: string; testing?: boolean; saving?: boolean }>();
defineEmits<{ disconnect: []; test: [] }>();
</script>

<template>
    <div class="flex items-center justify-between gap-4">
        <Button v-if="connected" variant="subtle" @click="$emit('disconnect')">Disconnect</Button>
        <span v-else />
        <div class="flex items-center gap-2">
            <Button v-if="test" :loading="testing" :tooltip="test" @click="$emit('test')">Test</Button>
            <Button type="submit" variant="primary" icon="check" :loading="saving && !testing">Save</Button>
        </div>
    </div>
</template>
