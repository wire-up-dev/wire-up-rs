export const calendarHeadCell = 'size-8 text-center text-xs font-medium text-zinc-500 dark:text-zinc-300';

export const calendarCell = 'p-0 text-center';

export const calendarDay =
    'inline-flex size-8 items-center justify-center rounded-md text-sm text-zinc-800 hover:bg-zinc-800/5 dark:text-white dark:hover:bg-white/10 data-[today]:font-semibold data-[today]:text-accent data-[outside-view]:text-zinc-500 data-[disabled]:pointer-events-none data-[disabled]:opacity-40 data-[unavailable]:line-through data-[selected]:bg-accent data-[selected]:text-accent-foreground data-[selected]:hover:bg-accent data-[highlighted]:bg-accent/10 data-[selection-start]:bg-accent data-[selection-start]:text-accent-foreground data-[selection-end]:bg-accent data-[selection-end]:text-accent-foreground dark:data-[today]:text-white dark:data-[outside-view]:text-zinc-300';

export const calendarPopover =
    'z-50 rounded-lg border border-zinc-200 bg-white p-3 shadow-lg dark:border-white/10 dark:bg-zinc-700';

export const pickerCellSize = 'size-11 sm:size-10';

export const pickerHeadCell =
    'flex size-11 items-center justify-center text-sm font-medium text-zinc-500 sm:size-10 dark:text-zinc-300';

export const pickerNavButton =
    'flex size-10 items-center justify-center rounded-lg text-zinc-500 hover:bg-zinc-100 hover:text-zinc-800 data-[disabled]:pointer-events-none data-[disabled]:opacity-50 sm:size-8 dark:text-zinc-300 dark:hover:bg-white/5 dark:hover:text-white';

export const pickerPopover =
    'z-50 overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs outline-hidden dark:border-white/10 dark:bg-zinc-700';

export function pickerTrigger(size: 'base' | 'sm', invalid: boolean): string {
    return [
        'group/date-picker flex w-full cursor-default items-center overflow-hidden border bg-white py-2 shadow-xs disabled:shadow-none dark:bg-white/10 dark:disabled:bg-white/[7%]',
        size === 'sm' ? 'h-8 rounded-md ps-3 pe-2 text-sm' : 'h-10 rounded-lg px-3 text-base sm:text-sm',
        invalid ? 'border-red-500' : 'border-zinc-200 border-b-zinc-300/80 dark:border-white/10',
    ].join(' ');
}

export function pickerWeekday(value: string, locale: string): string {
    return ['en', 'es', 'de', 'fr', 'it', 'pt'].includes(locale.split('-')[0]) ? value.slice(0, 2) : value;
}
