<script setup lang="ts">
import StatusBadge from '@/components/admin/StatusBadge.vue';
import { Button, Card, Heading, Text } from '@/components/ui';

defineProps<{ name: string; description: string; connected: boolean; unreadable?: boolean }>();
defineEmits<{ open: [] }>();
</script>

<template>
    <Card class="h-full space-y-4">
        <div class="flex items-start justify-between gap-3">
            <div
                class="flex size-12 shrink-0 items-center justify-center rounded-xl bg-white ring-1 ring-zinc-950/5 dark:bg-white/5 dark:ring-white/10"
            >
                <slot name="logo" />
            </div>
            <Button
                size="sm"
                :aria-label="`${connected || unreadable ? 'Manage' : 'Connect'} ${name}`"
                @click="$emit('open')"
                >{{ connected || unreadable ? 'Manage' : 'Connect' }}</Button
            >
        </div>

        <div class="space-y-1">
            <div class="flex flex-wrap items-center gap-2">
                <Heading size="lg" :level="2">{{ name }}</Heading>
                <StatusBadge v-if="unreadable" color="amber">Needs attention</StatusBadge>
                <StatusBadge v-else-if="connected" color="green">Connected</StatusBadge>
                <slot name="badge" />
            </div>
            <Text>{{ description }}</Text>
        </div>
    </Card>
</template>
