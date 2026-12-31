import { clearFailures, toast } from '@/lib/toast';

export async function copyText(text: string): Promise<boolean> {
    clearFailures('copy');

    try {
        await navigator.clipboard.writeText(text);

        return true;
    } catch {
        toast({
            text: 'Your browser didn’t allow copying. Select the text and copy it yourself.',
            variant: 'danger',
            about: 'copy',
        });

        return false;
    }
}
