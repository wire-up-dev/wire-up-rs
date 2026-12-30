import { watch } from 'vue';

const letters: Record<string, string> = {
    æ: 'ae',
    œ: 'oe',
    ß: 'ss',
    ø: 'o',
    đ: 'd',
    ð: 'd',
    ł: 'l',
    þ: 'th',
    ı: 'i',
};

export const slugCharacters = (text: string): string =>
    text
        .normalize('NFKD')
        .replace(/\p{M}/gu, '')
        .toLowerCase()
        .replace(/[æœßøđðłþı]/g, (letter) => letters[letter] ?? '')
        .replace(/[\s_]+/g, '-')
        .replace(/[^a-z0-9-]/g, '')
        .replace(/-{2,}/g, '-');

const hasOtherLetters = (text: string): boolean =>
    /[^a-zæœßøđðłþı]/u.test(
        text
            .normalize('NFKD')
            .toLowerCase()
            .replace(/[^\p{L}]/gu, ''),
    );

export const slugFromTitle = (title: string): string =>
    hasOtherLetters(title) ? '' : slugCharacters(title.replace(/['’]/g, '')).replace(/^-|-$/g, '').slice(0, 255);

interface Addressed {
    title: Record<string, string>;
    slugs: Record<string, string>;
    published_locales: string[];
}

export function useAddressFromTitle(form: Addressed, locked: (code: string) => boolean) {
    watch(
        () => [...form.published_locales],
        (codes) => {
            for (const code of codes) {
                if (!form.slugs[code] && !locked(code)) {
                    form.slugs[code] = slugFromTitle(form.title[code] ?? '');
                }
            }
        },
    );

    return (code: string, title: string): void => {
        const address = form.slugs[code] ?? '';
        const follows = address === '' || address === slugFromTitle(form.title[code] ?? '');

        form.title[code] = title;

        if (follows && !locked(code)) {
            form.slugs[code] = slugFromTitle(title);
        }
    };
}
