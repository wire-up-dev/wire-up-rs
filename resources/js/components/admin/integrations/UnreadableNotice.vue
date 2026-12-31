<script setup lang="ts">
import { Callout } from '@/components/ui';
</script>

<template>
    <Callout variant="warning" icon="exclamation-triangle" data-unreadable-notice>
        The saved key or password can’t be read. This usually happens after moving the site to another server. Enter it
        again.
    </Callout>
</template>
