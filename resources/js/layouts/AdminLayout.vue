<script setup lang="ts">
import { Head, router } from '@inertiajs/vue3';
import { computed } from 'vue';
import logo from '@/../images/logo-icon.svg';
import EditingPresence from '@/components/admin/EditingPresence.vue';
import { forgetRecent } from '@/components/admin/recent';
import { modal } from '@/lib/modals';
import {
    Dropdown,
    Header,
    Heading,
    Icon,
    Main,
    Menu,
    MenuItem,
    MenuSeparator,
    ModalTrigger,
    Profile,
    Sidebar,
    SidebarBrand,
    SidebarCollapse,
    SidebarGroup,
    SidebarHeader,
    SidebarItem,
    SidebarNav,
    SidebarToggle,
    Spacer,
    Text,
} from '@/components/ui';
import { isCurrent, useAdmin, type AdminNavItem } from '@/lib/admin';
import { openMediaGallery } from '@/lib/media';

const props = defineProps<{ title?: string }>();

const { admin, currentSection, url } = useAdmin();

const user = computed(() => admin.value?.user ?? { name: '', email: '', photo_url: null });

function select(item: AdminNavItem) {
    if (item.action === 'media') {
        openMediaGallery();
    }
}

function logout() {
    forgetRecent();
    router.post('/logout');
}
</script>

<template>
    <Head :title="props.title" />

    <div class="flex min-h-screen bg-white dark:bg-zinc-800">
        <Sidebar class="border-r border-zinc-200 bg-zinc-50 dark:border-zinc-700 dark:bg-zinc-900">
            <SidebarHeader>
                <SidebarBrand name="Wire Up" href="/" :logo="logo" external />
                <SidebarCollapse />
            </SidebarHeader>
            <SidebarNav v-if="admin">
                <SidebarItem
                    v-for="item in admin.items"
                    :key="item.href ?? item.label"
                    :icon="item.icon"
                    :href="item.href ?? undefined"
                    :current="item.href !== null && isCurrent(url, item.href)"
                    :badge="item.badge"
                    :label="item.label"
                    @click="select(item)"
                >
                    {{ item.label }}
                </SidebarItem>
                <SidebarGroup
                    v-if="admin.settings.length"
                    heading="Settings"
                    expandable
                    :expanded="currentSection !== null"
                    storage="wireup.sidebar.settings"
                >
                    <template #icon>
                        <span class="relative inline-flex shrink-0">
                            <Icon name="cog-6-tooth" variant="outline" class="size-4" />
                            <span
                                v-if="admin.update_available"
                                class="absolute -end-0.5 -top-0.5 size-2 animate-pulse rounded-full bg-red-500"
                            />
                        </span>
                    </template>
                    <SidebarItem
                        v-for="section in admin.settings"
                        :key="section.key"
                        :href="section.href"
                        :current="currentSection?.key === section.key"
                        :badge="section.badge"
                        :label="section.label"
                    >
                        {{ section.label }}
                    </SidebarItem>
                </SidebarGroup>
            </SidebarNav>
            <Spacer />
            <Text size="xs" variant="subtle" class="px-2 group-data-[collapsed]/sidebar:lg:hidden">
                Made with <a :href="'https://wire-up.dev'" target="_blank" class="underline">Wire Up</a>
                {{ admin?.version }}
            </Text>
        </Sidebar>

        <div class="flex min-w-0 flex-1 flex-col">
            <Header class="border-b border-zinc-200 bg-zinc-50 dark:border-zinc-700 dark:bg-zinc-900">
                <SidebarToggle />
                <div class="flex min-w-0 items-center max-md:[&_nav[aria-label=Breadcrumb]]:hidden">
                    <slot name="header" />
                </div>
                <Spacer />
                <EditingPresence class="me-3" />
                <ModalTrigger name="admin-search" shortcut="cmd.k">
                    <button
                        type="button"
                        class="relative flex h-10 w-10 items-center rounded-lg bg-zinc-800/5 text-sm hover:bg-zinc-800/10 lg:w-48 lg:ps-10 lg:pe-16 dark:bg-white/10 dark:hover:bg-white/15"
                        aria-label="Search"
                    >
                        <span
                            class="absolute inset-y-0 start-0 flex items-center ps-3 text-zinc-400/75 dark:text-white/60"
                        >
                            <Icon name="magnifying-glass" variant="mini" />
                        </span>
                        <span class="hidden flex-1 text-start font-medium text-zinc-400 lg:block dark:text-white/40"
                            >Search...</span
                        >
                        <span class="absolute inset-y-0 end-0 hidden items-center pe-4 text-xs text-zinc-400/75 lg:flex"
                            >⌘K</span
                        >
                    </button>
                </ModalTrigger>
                <Dropdown position="bottom" align="end">
                    <template #trigger>
                        <Profile size="sm" :name="user.name" :avatar="user.photo_url" />
                    </template>
                    <Menu class="max-w-56">
                        <div class="px-2 py-1.5">
                            <Text size="sm">Signed in as</Text>
                            <Heading class="truncate">{{ user.email }}</Heading>
                        </div>
                        <MenuSeparator />
                        <MenuItem icon="user" icon-variant="outline" href="/admin/account">Account</MenuItem>
                        <MenuItem icon="information-circle" icon-variant="outline" href="/admin/help">Help</MenuItem>
                        <MenuItem icon="command-line" icon-variant="outline" @select="modal('shortcuts').show()">
                            Keyboard shortcuts
                        </MenuItem>
                        <MenuSeparator />
                        <MenuItem icon="arrow-right-start-on-rectangle" icon-variant="outline" @select="logout">
                            Log out
                        </MenuItem>
                    </Menu>
                </Dropdown>
            </Header>
            <Main>
                <slot />
            </Main>
        </div>
    </div>
</template>
