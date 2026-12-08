import { reactive } from 'vue';

const storageKey = 'wireup.sidebar.collapsed';

function stored(): boolean {
    return typeof window !== 'undefined' && window.localStorage.getItem(storageKey) === '1';
}

export const sidebar = reactive({
    collapsed: stored(),
    mobileOpen: false,
});

export function toggleSidebarCollapsed(): void {
    sidebar.collapsed = !sidebar.collapsed;

    if (typeof window !== 'undefined') {
        window.localStorage.setItem(storageKey, sidebar.collapsed ? '1' : '0');
    }
}

export function openSidebar(): void {
    sidebar.mobileOpen = true;
}

export function closeSidebar(): void {
    sidebar.mobileOpen = false;
}
