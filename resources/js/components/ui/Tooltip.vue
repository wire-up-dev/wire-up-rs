<script setup lang="ts">
import { TooltipContent, TooltipPortal, TooltipProvider, TooltipRoot, TooltipTrigger } from 'reka-ui';

withDefaults(
    defineProps<{
        content?: string;
        position?: 'top' | 'bottom' | 'left' | 'right';
    }>(),
    { position: 'top' },
);
</script>

<template>
    <slot v-if="!content" />
    <TooltipProvider v-else :delay-duration="300" ignore-non-keyboard-focus>
        <TooltipRoot>
            <TooltipTrigger as-child>
                <slot />
            </TooltipTrigger>
            <TooltipPortal>
                <TooltipContent
                    :side="position"
                    :side-offset="6"
                    class="z-50 rounded-md bg-zinc-800 px-2.5 py-1.5 text-xs font-medium text-white shadow-sm dark:bg-zinc-700"
                >
                    {{ content }}
                </TooltipContent>
            </TooltipPortal>
        </TooltipRoot>
    </TooltipProvider>
</template>
