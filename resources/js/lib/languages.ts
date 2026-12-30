const names = new Intl.DisplayNames(['en'], { type: 'language' });

export const languageName = (code: string): string => names.of(code) ?? code;

export function plainText(html: string): string {
    const spaced = html.replace(/<br\s*\/?>|<\/(p|div|li|h[1-6])>/gi, ' $&');

    return (new DOMParser().parseFromString(spaced, 'text/html').body.textContent ?? '').replace(/\s+/g, ' ').trim();
}
