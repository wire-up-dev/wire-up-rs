export function containsWords(text: string, search: string): boolean {
    const haystack = text.toLowerCase();

    return search
        .toLowerCase()
        .split(/\s+/)
        .every((word) => haystack.includes(word));
}
