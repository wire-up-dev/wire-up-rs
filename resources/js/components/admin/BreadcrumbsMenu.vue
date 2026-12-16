<script setup lang="ts">
import { computed } from 'vue';
import { Dropdown, Menu, MenuItem, NavbarItem } from '@/components/ui';

const props = defineProps<{ title: string; parent: { label: string; href: string } }>();

const short = computed(() => (props.title.length > 22 ? `${props.title.slice(0, 22).trimEnd()}...` : props.title));
</script>

<template>
    <div class="md:hidden">
        <Dropdown>
            <template #trigger>
                <NavbarItem icon-trailing="chevron-down">{{ short }}</NavbarItem>
            </template>
            <Menu>
                <MenuItem :href="parent.href">{{ parent.label }}</MenuItem>
            </Menu>
        </Dropdown>
    </div>
</template>
