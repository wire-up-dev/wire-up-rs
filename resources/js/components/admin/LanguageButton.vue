<script setup lang="ts">
import { Badge, Tooltip } from '@/components/ui';
import { languageName } from '@/lib/languages';

defineProps<{ locale: string; inset?: string }>();
defineEmits<{ change: [] }>();
</script>

<template>
    <Tooltip content="Change language">
        <Badge
            as="button"
            size="sm"
            :inset="inset"
            class="py-0.5! text-xs"
            :aria-label="`${locale.toUpperCase()}, ${languageName(locale)}. Change language`"
            data-language-button
            @click.prevent="$emit('change')"
            >{{ locale.toUpperCase() }}</Badge
        >
    </Tooltip>
</template>
