import type { InjectionKey } from 'vue';

export type RadioVariant = 'default' | 'segmented';
export type RadioSize = 'base' | 'sm';

export const radioVariantKey: InjectionKey<RadioVariant> = Symbol('radio-variant');
export const radioSizeKey: InjectionKey<RadioSize> = Symbol('radio-size');
