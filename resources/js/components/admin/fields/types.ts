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
    choices: { value: string; label: string }[];
    minutes: boolean;
};

export type Currency = { symbol: string; decimals: number };

export type FieldScalar = string | number | boolean | null;

export type FieldValue = FieldScalar | string[] | Record<string, FieldScalar>;

export type FieldData = Record<string, FieldValue>;
