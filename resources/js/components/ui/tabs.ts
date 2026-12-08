import type { InjectionKey } from 'vue';

export type TabsVariant = 'default' | 'segmented' | 'pills';
export type TabsSize = 'base' | 'sm';

export interface TabsStyle {
    variant: TabsVariant;
    size: TabsSize;
}

export const tabsStyleKey: InjectionKey<TabsStyle> = Symbol('tabs-style');

export const tabsRegisterKey: InjectionKey<(name: string) => void> = Symbol('tabs-register');
