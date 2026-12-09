import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/vue3';
import AdminShell from './layouts/AdminShell.vue';

const standalone = new Set(['Error', 'Ui']);

void createInertiaApp({
    serverHead: true,
    layout: (name) => (standalone.has(name) ? null : AdminShell),
    progress: {
        color: '#2563eb',
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
