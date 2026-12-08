import { reactive } from 'vue';

export type ToastVariant = 'default' | 'success' | 'warning' | 'danger';

export interface ToastOptions {
    heading?: string;
    text: string;
    variant?: ToastVariant;
    duration?: number;
}

export interface ToastItem extends ToastOptions {
    id: number;
    variant: ToastVariant;
}

export const toasts = reactive<ToastItem[]>([]);

let nextId = 1;

export function toast(options: ToastOptions): void {
    const item: ToastItem = { id: nextId++, variant: 'default', duration: 5000, ...options };
    toasts.push(item);

    if (item.duration && item.duration > 0) {
        setTimeout(() => dismissToast(item.id), item.duration);
    }
}

export function dismissToast(id: number): void {
    const index = toasts.findIndex((item) => item.id === id);

    if (index !== -1) {
        toasts.splice(index, 1);
    }
}
