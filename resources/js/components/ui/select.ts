import type { InjectionKey, Ref } from 'vue';

export type SelectVariant = 'default' | 'listbox';
export type SelectValue = string | number;

export interface SelectRegistry {
    variant: SelectVariant;
    indicator: 'check' | 'checkbox';
    labels: Map<SelectValue, string>;
    register: (value: SelectValue, label: string) => void;
    unregister: (value: SelectValue) => void;
}

export const selectRegistryKey: InjectionKey<SelectRegistry> = Symbol('select-registry');

export const selectSearchKey: InjectionKey<Ref<string>> = Symbol('select-search');
