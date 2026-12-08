import type { InjectionKey, Ref } from 'vue';

export type AccordionVariant = 'default' | 'reverse';

export const accordionKey: InjectionKey<{
    transition: boolean;
    variant: AccordionVariant;
    register: (value: string, expanded: boolean) => void;
}> = Symbol('accordion');

export const accordionItemKey: InjectionKey<{ disabled: Ref<boolean> }> = Symbol('accordion-item');
