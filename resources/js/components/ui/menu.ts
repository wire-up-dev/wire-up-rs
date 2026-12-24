import type { InjectionKey } from 'vue';

export interface DropdownPlacement {
    position: 'top' | 'bottom' | 'left' | 'right';
    align: 'start' | 'center' | 'end';
}

export const dropdownPlacementKey: InjectionKey<DropdownPlacement> = Symbol('dropdown-placement');

export const menuItemClasses =
    'flex w-full cursor-default items-center gap-2 rounded-md px-2 py-1.5 text-sm pointer-coarse:py-2.5 text-zinc-800 select-none outline-hidden data-[highlighted]:bg-zinc-800/5 data-[disabled]:opacity-50 dark:text-white dark:data-[highlighted]:bg-white/10';
