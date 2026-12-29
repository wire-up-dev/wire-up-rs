<script setup lang="ts">
import { provide } from 'vue';
import { cn } from '@/lib/cn';
import Pagination from './Pagination.vue';
import type { Paginator } from './pagination';

const props = defineProps<{ paginate?: Paginator; scroll?: boolean; class?: string }>();

provide('tableScrolls', props.scroll ?? false);
</script>

<template>
    <div :class="cn('grid gap-4', props.class)">
        <div
            :class="
                cn(
                    '-m-1 overflow-x-auto p-1',
                    scroll && 'max-h-[calc(100dvh-12rem)] overflow-y-auto overscroll-contain scroll-pt-12 pt-0',
                )
            "
        >
            <table class="w-full table-auto text-sm">
                <slot />
            </table>
        </div>
        <Pagination v-if="paginate" :paginator="paginate" />
    </div>
</template>
