<script setup lang="ts">
import { Button, Card, Heading, Text } from '@/components/ui';

defineProps<{ name: string; description: string; connected: boolean }>();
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
                :variant="connected ? 'primary' : 'outline'"
                :icon="connected ? 'check' : undefined"
                :aria-label="connected ? `Connected: ${name}` : `Connect ${name}`"
                @click="$emit('open')"
                >{{ connected ? 'Connected' : 'Connect' }}</Button
            >
        </div>

        <div class="space-y-1">
            <div class="flex items-center gap-2">
                <Heading size="lg" :level="2">{{ name }}</Heading>
                <slot name="badge" />
            </div>
            <Text>{{ description }}</Text>
        </div>
    </Card>
</template>
