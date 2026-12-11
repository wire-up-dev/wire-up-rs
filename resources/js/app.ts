import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/vue3';
import AdminShell from './layouts/AdminShell.vue';

const standalone = new Set(['Error', 'Ui']);

if (typeof document !== 'undefined') {
    document.cookie = `admin_timezone=${Intl.DateTimeFormat().resolvedOptions().timeZone}; path=/admin; max-age=31536000; samesite=lax`;
}

void createInertiaApp({
    serverHead: true,
    layout: (name) => (standalone.has(name) ? null : AdminShell),
    progress: {
        color: '#f25a1f',
    },
    defaults: {
        visitOptions: (_href, options) => ({
            ...options,
            viewTransition:
                options.viewTransition ||
                (options.method === 'get' &&
                    !options.only?.length &&
                    !options.except?.length &&
                    !options.preserveState),
        }),
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
