import { usePage } from '@inertiajs/vue3';
import { computed } from 'vue';
import type { IconName } from '@/components/ui';
import type { Appearance } from '@/lib/appearance';

export type AdminNavGroup = 'content' | 'customers' | 'manage';

export interface AdminNavItem {
    group: AdminNavGroup | null;
    label: string;
    icon: IconName;
    href: string | null;
    action?: 'media';
    badge: string | number | null;
}

export interface PillTab {
    label: string;
    href: string;
    badge?: string | null;
}

export const ACCOUNT_TABS: PillTab[] = [
    { label: 'Profile', href: '/admin/account' },
    { label: 'Password', href: '/admin/account/password' },
    { label: 'Security', href: '/admin/account/security' },
    { label: 'Appearance', href: '/admin/account/appearance' },
];

export interface AdminSettingsTab {
    label: string;
    href: string;
    badge: string | null;
}

export interface AdminSettingsSection {
    key: string;
    label: string;
    href: string;
    badge: string | null;
    tabs: AdminSettingsTab[];
}

export interface AdminShell {
    user: {
        name: string;
        email: string;
        photo_url: string | null;
        appearance: Appearance;
        single_key_shortcuts: boolean;
    };
    items: AdminNavItem[];
    settings: AdminSettingsSection[];
    update_available: boolean;
    site_name: string;
    version: string;
}

export function currentPath(url: string): string {
    return url.split('?')[0] ?? '';
}

export function isCurrent(url: string, href: string): boolean {
    const path = currentPath(url);

    return href === '/admin' ? path === '/admin' : path === href || path.startsWith(`${href}/`);
}

export function useAdmin() {
    const page = usePage<{ admin?: AdminShell | null }>();

    const admin = computed(() => page.props.admin ?? null);
    const currentSection = computed(
        () =>
            admin.value?.settings.find((section) => section.tabs.some((tab) => isCurrent(page.url, tab.href))) ?? null,
    );

    return { admin, currentSection, url: computed(() => page.url) };
}
