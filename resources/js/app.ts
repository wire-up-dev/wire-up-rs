import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/vue3';
import AdminShell from './layouts/AdminShell.vue';
import { rememberLists } from './lib/lists';

if (typeof document !== 'undefined') {
    document.cookie = `admin_timezone=${Intl.DateTimeFormat().resolvedOptions().timeZone}; path=/admin; max-age=31536000; samesite=lax`;
    rememberLists();
}

void createInertiaApp({
    serverHead: true,
    layout: (name, page) => (name === 'Ui' || (name === 'Error' && !page.props.admin) ? null : AdminShell),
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
