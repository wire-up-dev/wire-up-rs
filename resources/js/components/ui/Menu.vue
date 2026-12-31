<script setup lang="ts">
import { DropdownMenuContent, DropdownMenuPortal } from 'reka-ui';
import { inject } from 'vue';
import { cn } from '@/lib/cn';
import { dropdownPlacementKey, type DropdownPlacement } from './menu';

const props = defineProps<{ class?: string }>();

const fallback: DropdownPlacement = { position: 'bottom', align: 'start' };
const placement = inject(dropdownPlacementKey, fallback);
</script>

<template>
    <DropdownMenuPortal>
        <DropdownMenuContent
            :side="placement.position"
            :align="placement.align"
            :side-offset="6"
            :class="
                cn(
                    'z-50 max-h-(--reka-dropdown-menu-content-available-height) min-w-48 overflow-y-auto rounded-lg border border-zinc-200 bg-white p-1 shadow-lg dark:border-white/10 dark:bg-zinc-700',
                    props.class,
                )
            "
        >
            <slot />
        </DropdownMenuContent>
    </DropdownMenuPortal>
</template>
