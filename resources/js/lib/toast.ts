import { reactive } from 'vue';

export type ToastVariant = 'default' | 'success' | 'warning' | 'danger';

export interface ToastOptions {
    heading?: string;
    text: string;
    variant?: ToastVariant;
    duration?: number;
    action?: { label: string; run: () => void };
}

export interface ToastItem extends ToastOptions {
    id: number;
    variant: ToastVariant;
}

export const toasts = reactive<ToastItem[]>([]);

let nextId = 1;

export function toast(options: ToastOptions): number {
    const item: ToastItem = { id: nextId++, variant: 'default', duration: 5000, ...options };
    toasts.push(item);

    if (item.duration && item.duration > 0) {
        setTimeout(() => dismissToast(item.id), item.duration);
    }

    return item.id;
}

export function dismissToast(id: number): void {
    const index = toasts.findIndex((item) => item.id === id);

    if (index !== -1) {
        toasts.splice(index, 1);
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
        ...(link ? { action: { label: link.label, run: () => window.open(link.href, '_blank', 'noopener') } } : {}),
    });
}
