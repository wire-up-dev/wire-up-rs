function plain(text: string): string {
    return text
        .normalize('NFD')
        .replace(/\p{Diacritic}/gu, '')
        .toLowerCase();
}

export function containsWords(text: string, search: string): boolean {
    const haystack = plain(text);

    return plain(search)
        .split(/\s+/)
        .every((word) => haystack.includes(word));
}

export function tellingWords(search: string, filler: string[]): string {
    const words = search.split(/[\s?!.,]+/).filter(Boolean);
    const telling = words.filter((word) => !filler.includes(word.toLowerCase()));

    return (telling.length ? telling : words).join(' ');
}
