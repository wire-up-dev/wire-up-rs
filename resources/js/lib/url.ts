export function withScheme(value: string): string {
    const address = value.trim();

    return /^[^\s/:?#@]+\.[^\s/:?#@.]{2,}([/?#:]\S*)?$/.test(address) ? `https://${address}` : value;
}
