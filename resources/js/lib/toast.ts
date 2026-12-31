import { router } from '@inertiajs/vue3';
import { reactive } from 'vue';

export type ToastVariant = 'default' | 'success' | 'warning' | 'danger';

export interface ToastOptions {
    heading?: string;
    text: string;
    variant?: ToastVariant;
    duration?: number;
    about?: string;
    action?: { label: string; run: () => void };
}

export interface ToastItem extends ToastOptions {
    id: number;
    variant: ToastVariant;
    about: string;
    failure: boolean;
    paused: boolean;
}

export const toasts = reactive<ToastItem[]>([]);

const timers = new Map<number, { left: number; since: number; timer: ReturnType<typeof setTimeout> }>();

let nextId = 1;

function startTimer(id: number, left: number): void {
    timers.set(id, { left, since: Date.now(), timer: setTimeout(() => dismissToast(id), left) });
}

export function toast(options: ToastOptions): number {
    const failure = options.variant === 'danger' && options.duration === undefined;
    const item: ToastItem = {
        id: nextId++,
        variant: 'default',
        duration: failure ? 0 : 5000,
        about: window.location.pathname,
        ...options,
        failure,
        paused: false,
    };

    dismissWhere(
        (other) =>
            other.variant === item.variant &&
            other.heading === item.heading &&
            other.text === item.text &&
            other.action?.label === item.action?.label,
    );

    toasts.push(item);

    if (item.duration) {
        startTimer(item.id, item.duration);
    }

    return item.id;
}

export function dismissToast(id: number): void {
    const index = toasts.findIndex((item) => item.id === id);

    clearTimeout(timers.get(id)?.timer);
    timers.delete(id);

    if (index !== -1) {
        toasts.splice(index, 1);
    }
}

function dismissWhere(matches: (item: ToastItem) => boolean): void {
    toasts.filter(matches).forEach((item) => dismissToast(item.id));
}

export function clearFailures(about: string = window.location.pathname): void {
    dismissWhere((item) => item.failure && item.about === about);
}

export function pauseToast(item: ToastItem): void {
    const running = timers.get(item.id);

    if (!running || item.paused) {
        return;
    }

    clearTimeout(running.timer);
    running.left -= Date.now() - running.since;
    item.paused = true;
}

export function resumeToast(item: ToastItem): void {
    const running = timers.get(item.id);

    if (!running || !item.paused) {
        return;
    }

    item.paused = false;
    startTimer(item.id, running.left);
}

function follow(href: string): void {
    if (href.startsWith('/admin/')) {
        router.visit(href);
    } else {
        window.open(href, '_blank', 'noopener');
    }
}

export interface FlashToast {
    id: string;
    text: string;
    variant: ToastVariant;
    duration?: number | null;
    link?: { label: string; href: string } | null;
}

let lastFlash: string | null = null;

export function toastFlash(flash: FlashToast | null | undefined): void {
    if (!flash || flash.id === lastFlash) {
        return;
    }

    lastFlash = flash.id;
    const { link } = flash;

    toast({
        text: flash.text,
        variant: flash.variant,
        ...(flash.duration ? { duration: flash.duration } : {}),
        ...(link ? { action: { label: link.label, run: () => follow(link.href) } } : {}),
    });
}
