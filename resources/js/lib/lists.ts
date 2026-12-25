import { router } from '@inertiajs/vue3';

const KEY = 'admin.list';

function remembered(): { path: string; url: string } | null {
    try {
        return JSON.parse(sessionStorage.getItem(KEY) ?? 'null');
    } catch {
        return null;
    }
}

function remember(address: string): void {
    const { pathname, search } = new URL(address, window.location.origin);
    const list = remembered();

    if (list && pathname.startsWith(`${list.path}/`)) {
        return;
    }

    try {
        if (pathname === '/admin') {
            sessionStorage.removeItem(KEY);
        } else {
            sessionStorage.setItem(KEY, JSON.stringify({ path: pathname, url: pathname + search }));
        }
    } catch {
        return;
    }
}

export function rememberLists(): void {
    router.on('navigate', (event) => remember(event.detail.page.url));
}

export function listUrl(path: string): string {
    const list = remembered();

    return list?.path === path ? list.url : path;
}
