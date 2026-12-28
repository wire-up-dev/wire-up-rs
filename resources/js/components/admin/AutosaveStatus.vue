<script setup lang="ts">
import { Text } from '@/components/ui';
import type { AutosaveStatus } from '@/lib/autosave';
import { relativeTime } from '@/lib/time';

defineProps<{ status: AutosaveStatus; edited: string }>();
</script>

<template>
    <Text size="sm" role="status" data-autosave-status>
        <template v-if="status === 'kept'">Changes autosaved</template>
        <template v-else-if="status === 'failed'">Autosave failed. Trying again.</template>
        <template v-else-if="status === 'signed-out'"
            >You’re signed out. Sign in in another tab to keep your changes.</template
        >
        <template v-else-if="status === 'off'">Autosave is off</template>
        <template v-else>Last edited {{ relativeTime(edited) }}</template>
    </Text>
</template>
