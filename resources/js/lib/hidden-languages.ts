import { onBeforeUnmount } from 'vue';
import { hasText, type TextGroup } from '@/lib/missing-texts';
import { dismissToast, toast } from '@/lib/toast';

export function useHiddenLanguages(options: {
    locales: () => { code: string; name: string }[];
    groups: () => TextGroup[];
    published: () => string[];
    waiting: () => boolean;
    turnOn: (codes: string[]) => void;
}) {
    const written = (code: string): string =>
        JSON.stringify(
            options
                .groups()
                .flatMap((group) => group.texts.map(({ texts }) => (texts as Record<string, unknown>)?.[code])),
        );
    const snapshot = (): Record<string, string> =>
        Object.fromEntries(options.locales().map(({ code }) => [code, written(code)]));

    let live = snapshot();
    let shown: number | null = null;

    function dismiss(): void {
        if (shown !== null) {
            dismissToast(shown);
        }

        shown = null;
    }

    function changed(): string[] {
        const everything = options.waiting();

        return options
            .locales()
            .map(({ code }) => code)
            .filter(
                (code) =>
                    !options.published().includes(code) &&
                    options.groups().some((group) => group.texts.some(({ texts }) => hasText(texts, code))) &&
                    (everything || live[code] !== written(code)),
            );
    }

    function published(codes: string[]): void {
        live = snapshot();
        dismiss();

        if (codes.length === 0) {
            return;
        }

        const names = new Intl.ListFormat('en').format(
            options
                .locales()
                .filter(({ code }) => codes.includes(code))
                .map(({ name }) => name),
        );

        shown = toast({
            text: `${names} ${codes.length === 1 ? 'is' : 'are'} turned off, so visitors can’t see ${codes.length === 1 ? 'that translation' : 'those translations'}.`,
            variant: 'warning',
            duration: 10_000,
            action: { label: `Turn on ${names}`, run: () => options.turnOn(codes) },
        });
    }

    onBeforeUnmount(dismiss);

    return { changed, published };
}
