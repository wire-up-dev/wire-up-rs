export type ToolbarItem =
    | 'heading'
    | 'bold'
    | 'italic'
    | 'underline'
    | 'strike'
    | 'textcolor'
    | 'bullet'
    | 'ordered'
    | 'align'
    | 'link'
    | 'undo'
    | 'redo'
    | 'badge'
    | 'source'
    | 'separator'
    | 'spacer';

export const defaultToolbar =
    'heading | bold italic underline | textcolor | bullet ordered | align | link ~ undo redo | badge | source';

export function parseToolbar(items: string): ToolbarItem[] {
    return items
        .split(/\s+/)
        .filter(Boolean)
        .map((item) => (item === '|' ? 'separator' : item === '~' ? 'spacer' : (item as ToolbarItem)));
}
