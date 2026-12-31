<script setup lang="ts">
import { computed } from 'vue';
import { Badge, Button, Dropdown, Menu, Tooltip } from '@/components/ui';

export interface LocaleOption {
    code: string;
    name: string;
}

const props = defineProps<{ locales: LocaleOption[]; active: string[]; live: boolean }>();

const shown = computed(() => (props.locales.length === 5 ? props.locales : props.locales.slice(0, 4)));
const color = (code: string) => (props.live && props.active.includes(code) ? 'green' : 'zinc');
const more = computed(() => (props.locales.length > 5 ? props.locales.slice(4) : []));
</script>

<template>
    <div class="flex cursor-default items-center gap-1 whitespace-nowrap">
        <Tooltip v-for="locale in shown" :key="locale.code" :content="locale.name">
            <Badge class="uppercase" size="sm" :color="color(locale.code)">
                {{ locale.code }}
            </Badge>
        </Tooltip>
        <Dropdown v-if="more.length > 0" align="end">
            <template #trigger>
                <Button class="uppercase" size="xs" variant="subtle">+ {{ more.length }} more</Button>
            </template>
            <Menu class="max-w-2xl flex-wrap">
                <Tooltip v-for="locale in more" :key="locale.code" :content="locale.name">
                    <Badge class="my-0.5 uppercase" size="sm" :color="color(locale.code)">
                        {{ locale.code }}
                    </Badge>
                </Tooltip>
            </Menu>
        </Dropdown>
    </div>
</template>
