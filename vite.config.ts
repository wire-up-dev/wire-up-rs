import inertia from '@inertiajs/vite';
import tailwindcss from '@tailwindcss/vite';
import vue from '@vitejs/plugin-vue';
import laravel from 'laravel-vite-plugin';
import { defineConfig, lazyPlugins } from 'vite-plus';

export default defineConfig({
    lint: {
        ignorePatterns: ['public/**', 'bootstrap/ssr/**', 'storage/**', 'target/**'],
        options: { denyWarnings: true, typeAware: true, typeCheck: true },
    },
    fmt: {
        printWidth: 120,
        tabWidth: 4,
        singleQuote: true,
        ignorePatterns: ['**/*.md', 'resources/views/**', 'tests/fixtures/views/**'],
    },
    plugins: lazyPlugins(() => [
        laravel({
            input: [
                'resources/js/app.ts',
                'resources/css/site.css',
                'resources/css/auth.css',
                'resources/js/site.ts',
                'resources/js/code.ts',
            ],
            refresh: ['resources/views/**'],
            // The Rust server uses HTTP by default.
            detectTls: 'wire-up-rs.test',
        }),
        inertia(),
        vue({
            template: {
                transformAssetUrls: {
                    base: null,
                    includeAbsolute: false,
                },
            },
        }),
        tailwindcss(),
    ]),
    server: {
        host: 'wire-up-rs.test',
        // The app writes to storage/ and Cargo to target/: neither is a change to the frontend.
        watch: { ignored: ['**/storage/**', '**/target/**'] },
    },
});
