export type EditorField = {
    key: string;
    type: string;
    label: string;
    help: string;
    required: boolean;
    translatable: boolean;
    compact: boolean;
    options: string[];
    multiple: boolean;
    linkable: boolean;
    record_type_id: number | null;
    minutes: boolean;
};

export const isTranslatedText = (field: EditorField): boolean =>
    field.translatable && ['text', 'textarea', 'rich-text'].includes(field.type);

export type Currency = { symbol: string; decimals: number };

export type FieldScalar = string | number | boolean | null;

export type FieldValue = FieldScalar | string[] | Record<string, FieldScalar>;

export type FieldData = Record<string, FieldValue>;
