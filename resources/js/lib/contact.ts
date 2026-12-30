export function emailLink(email: string): string {
    return `mailto:${encodeURIComponent(email).replace('%40', '@')}`;
}

export function phoneLink(phone: string): string | undefined {
    const [number = ''] = phone.split(/[a-z;,#/]/i);
    const digits = number.replace(/[^\d]/g, '');

    return digits.length < 3 ? undefined : `tel:${number.trim().startsWith('+') ? '+' : ''}${digits}`;
}

export const noEmailReason = (email: string | null | undefined): string =>
    email ? 'no email provider is set up' : 'the booking has no email address';
