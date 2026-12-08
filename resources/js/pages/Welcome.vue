<script setup lang="ts">
defineProps<{
    laravelVersion: string;
}>();
</script>

<template>
    <div class="flex min-h-screen flex-col items-center justify-center gap-6 bg-white px-6 text-zinc-600">
        <h1 class="text-4xl font-semibold tracking-tight text-zinc-900">Wire Up</h1>
        <p class="text-sm">Laravel for Rust v{{ laravelVersion }} · Inertia · Vue</p>
        <a
            href="https://laravel.com/rust/docs"
            target="_blank"
            class="text-xs font-medium text-zinc-400 underline decoration-zinc-500/30 underline-offset-4 transition hover:decoration-zinc-500"
        >
            Documentation
        </a>
    </div>
</template>
