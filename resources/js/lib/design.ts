import type { MediaValue } from './media';

export type Palette = Record<string, string | null>;
export type ImageField = 'logo_header' | 'logo_header_dark' | 'logo_footer' | 'logo_footer_dark' | 'auth_image';
export type NumberField = 'container_width' | 'gutter' | 'header_height' | 'header_logo_height';
export type LayoutSection = 'header' | 'footer' | 'auth';

export interface DesignForm {
    theme: string;
    colors: Palette;
    theme_dark: boolean;
    colors_dark: Palette;
    heading_font: string;
    body_font: string;
    heading_font_custom: string;
    body_font_custom: string;
    heading_size: string;
    body_size: string;
    body_leading: string;
    list_indent: string;
    radius: string;
    button_radius: string;
    border_width: string;
    container: string;
    container_width: number | null;
    gutter: number | null;
    block_spacing: string;
    block_space_top: boolean;
    page_transitions: boolean;
    header_layout: string;
    header_transparent: boolean;
    header_sticky: boolean;
    header_theme_toggle: boolean;
    header_logo_size: string;
    header_height: number | null;
    header_logo_height: number | null;
    header_nav_size: string;
    header_nav_hover: string;
    footer_layout: string;
    footer_transparent: boolean;
    footer_credit: string;
    footer_credit_url: string;
    auth_layout: string;
    auth_image_side: string;
    custom_css: string;
    logo_header: MediaValue | null;
    logo_header_dark: MediaValue | null;
    logo_footer: MediaValue | null;
    logo_footer_dark: MediaValue | null;
    auth_image: MediaValue | null;
}

export interface Entry {
    key: string;
    value: string;
}

export interface DesignOptions {
    presets: { key: string; label: string; colors: Record<string, string>; colors_dark: Record<string, string> }[];
    slots: { key: string; label: string; group: string; optional: boolean }[];
    fonts: { key: string; label: string; stack: string; google: string }[];
    heading_sizes: Entry[];
    body_sizes: Entry[];
    body_leadings: Entry[];
    list_indents: Entry[];
    radii: Entry[];
    button_radii: Entry[];
    border_widths: Entry[];
    containers: Entry[];
    block_spacings: Entry[];
    element_sizes: Entry[];
    nav_hover_states: Entry[];
    header_layouts: { key: string; label: string }[];
    footer_layouts: { key: string; label: string }[];
    auth_layouts: { key: string; label: string }[];
    limits: Record<NumberField, { min: number; max: number }>;
}
