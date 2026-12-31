<script setup lang="ts">
import HeadingLevel from './HeadingLevel.vue';
import MoreOptions from './MoreOptions.vue';

defineProps<{ target: Record<string, unknown> }>();
</script>

<template>
    <MoreOptions :used="Boolean(target.headingLevel)">
        <HeadingLevel :target="target" />
    </MoreOptions>
</template>
