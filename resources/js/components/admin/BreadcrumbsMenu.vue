<script setup lang="ts">
import { Dropdown, Menu, MenuItem, NavbarItem } from '@/components/ui';

defineProps<{ title: string; parent: { label: string; href: string } }>();
</script>

<template>
    <div class="min-w-0 md:hidden" data-breadcrumbs-menu>
        <h1 class="sr-only">{{ title }}</h1>
        <Dropdown>
            <template #trigger>
                <NavbarItem icon-trailing="chevron-down" class="max-w-full px-2"
                    ><span class="truncate">{{ title }}</span></NavbarItem
                >
            </template>
            <Menu>
                <MenuItem :href="parent.href">{{ parent.label }}</MenuItem>
            </Menu>
        </Dropdown>
    </div>
</template>
