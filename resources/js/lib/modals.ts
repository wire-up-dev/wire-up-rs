import { reactive } from 'vue';

const open = reactive<Record<string, boolean>>({});

export function isModalOpen(name: string): boolean {
    return open[name] === true;
}

export function setModalOpen(name: string, value: boolean): void {
    open[name] = value;
}

export function modal(name: string) {
    return {
        show: () => setModalOpen(name, true),
        close: () => setModalOpen(name, false),
        toggle: () => setModalOpen(name, !isModalOpen(name)),
    };
}
