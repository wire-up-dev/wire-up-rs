<script setup lang="ts">
import { Text } from '@/components/ui';
import { shortDay } from '@/lib/time';

export interface PublishingDay {
    kind: 'starts' | 'ends' | 'ended';
    at: string;
}

defineProps<{ date: PublishingDay | null }>();

const words = { starts: 'Goes live', ends: 'Comes down', ended: 'Came down' };
</script>

<template>
    <Text v-if="date" size="sm" class="mt-1 whitespace-nowrap" data-publishing-date>
        {{ words[date.kind] }} {{ shortDay(date.at) }}
    </Text>
</template>
