<script setup lang="ts">
import { cn } from '@/lib/cn';
import Pagination from './Pagination.vue';
import type { Paginator } from './pagination';

const props = defineProps<{ paginate?: Paginator; class?: string }>();
</script>

<template>
    <div :class="cn('grid gap-4', props.class)">
        <div class="-m-1 overflow-x-auto p-1">
            <table class="w-full table-auto text-sm">
                <slot />
            </table>
        </div>
        <Pagination v-if="paginate" :paginator="paginate" />
    </div>
</template>
