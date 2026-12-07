use iced::{Color, Font, Theme, font};

pub(crate) const BOLD_FONT: Font = Font {
    weight: font::Weight::Bold,
    ..Font::DEFAULT
};

pub(crate) const SEMIBOLD_FONT: Font = Font {
    weight: font::Weight::Semibold,
    ..Font::DEFAULT
};

pub(crate) const DEFAULT_CORNER_RADIUS: f32 = 10.0;
pub(crate) const MIN_CORNER_RADIUS: f32 = 0.0;
pub(crate) const MAX_CORNER_RADIUS: f32 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CornerRadii {
    pub lg: f32,
    pub md: f32,
    pub sm: f32,
    pub xs: f32,
}

impl CornerRadii {
    pub(crate) fn from_base(base: f32) -> Self {
        let scale = base.clamp(MIN_CORNER_RADIUS, MAX_CORNER_RADIUS) / DEFAULT_CORNER_RADIUS;
        Self {
            lg: 12.0 * scale,
            md: 10.0 * scale,
            sm: 8.0 * scale,
            xs: 6.0 * scale,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum AppTheme {
    #[default]
    Dark,
    Light,
}

impl AppTheme {
    pub(crate) fn is_light(self) -> bool {
        matches!(self, AppTheme::Light)
    }

    pub(crate) fn to_iced_theme(self) -> Theme {
        match self {
            AppTheme::Dark => Theme::Dark,
            AppTheme::Light => Theme::Light,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            AppTheme::Dark => "dark",
            AppTheme::Light => "light",
        }
    }

    pub(crate) fn from_str(s: &str) -> Option<Self> {
        match s.trim() {
            "dark" => Some(AppTheme::Dark),
            "light" => Some(AppTheme::Light),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Palette {
    pub window_bg: Color,
    pub surface: Color,
    pub surface_elevated: Color,
    pub surface_header: Color,
    pub canvas_bg: Color,
    pub grid_line: Color,
    pub grid_line_major: Color,
    pub weekend_cell_bg: Color,
    pub calendar_today_red: Color,
    pub input_bg: Color,
    pub table_header_bg: Color,
    pub border_subtle: Color,
    pub border: Color,
    pub border_strong: Color,
    pub border_focus: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub text_subtle: Color,
    pub button_primary: Color,
    pub button_primary_hover: Color,
    pub button_primary_border: Color,
    pub button_secondary: Color,
    pub button_secondary_hover: Color,
    pub button_secondary_border: Color,
    pub nav_active_bg: Color,
    pub nav_hover_bg: Color,
    pub pill_active_bg: Color,
    pub pill_active_hover: Color,
    pub pill_active_border: Color,
    pub danger_bg: Color,
    pub danger_hover: Color,
    pub danger_border: Color,
    pub danger_text: Color,
    pub accent_bg: Color,
    pub accent_border: Color,
    pub accent_text: Color,
    pub selection: Color,
    pub modal_backdrop: Color,
}

impl Palette {
    pub(crate) fn from_theme(theme: &Theme) -> Self {
        if theme.extended_palette().is_dark {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub(crate) fn dark() -> Self {
        Self {
            window_bg: Color::from_rgb(0.125, 0.133, 0.145),
            surface: Color::from_rgb(0.15, 0.15, 0.15),
            surface_elevated: Color::from_rgb(0.16, 0.16, 0.16),
            surface_header: Color::from_rgb(0.19, 0.19, 0.19),
            canvas_bg: Color::from_rgb(0.11, 0.11, 0.11),
            grid_line: Color::from_rgb(0.155, 0.155, 0.16),
            grid_line_major: Color::from_rgb(0.205, 0.205, 0.215),
            weekend_cell_bg: Color::from_rgb(0.125, 0.125, 0.125),
            calendar_today_red: Color::from_rgb(0.95, 0.28, 0.25),
            input_bg: Color::from_rgb(0.13, 0.13, 0.13),
            table_header_bg: Color::from_rgb(0.20, 0.20, 0.20),
            border_subtle: Color::from_rgb(0.19, 0.19, 0.19),
            border: Color::from_rgb(0.25, 0.25, 0.25),
            border_strong: Color::from_rgb(0.34, 0.34, 0.34),
            border_focus: Color::from_rgb(0.48, 0.48, 0.48),
            text_primary: Color::from_rgb(0.92, 0.92, 0.92),
            text_secondary: Color::from_rgb(0.76, 0.76, 0.76),
            text_muted: Color::from_rgb(0.62, 0.62, 0.62),
            text_subtle: Color::from_rgb(0.48, 0.48, 0.48),
            button_primary: Color::from_rgb(0.24, 0.24, 0.24),
            button_primary_hover: Color::from_rgb(0.32, 0.32, 0.32),
            button_primary_border: Color::from_rgb(0.38, 0.38, 0.38),
            button_secondary: Color::from_rgb(0.19, 0.19, 0.19),
            button_secondary_hover: Color::from_rgb(0.26, 0.26, 0.26),
            button_secondary_border: Color::from_rgb(0.30, 0.30, 0.30),
            nav_active_bg: Color::from_rgb(0.30, 0.30, 0.30),
            nav_hover_bg: Color::from_rgb(0.23, 0.23, 0.23),
            pill_active_bg: Color::from_rgb(0.30, 0.30, 0.30),
            pill_active_hover: Color::from_rgb(0.36, 0.36, 0.36),
            pill_active_border: Color::from_rgb(0.54, 0.54, 0.54),
            danger_bg: Color::from_rgb(0.30, 0.20, 0.20),
            danger_hover: Color::from_rgb(0.45, 0.20, 0.20),
            danger_border: Color::from_rgb(0.55, 0.28, 0.28),
            danger_text: Color::from_rgb(0.95, 0.75, 0.75),
            accent_bg: Color::from_rgb(0.20, 0.25, 0.32),
            accent_border: Color::from_rgb(0.40, 0.56, 0.76),
            accent_text: Color::WHITE,
            selection: Color::from_rgb(0.32, 0.32, 0.32),
            modal_backdrop: Color::from_rgba(0.0, 0.0, 0.0, 0.55),
        }
    }

    pub(crate) fn light() -> Self {
        Self {
            window_bg: Color::from_rgb(0.98, 0.98, 0.99),
            surface: Color::from_rgb(0.95, 0.96, 0.97),
            surface_elevated: Color::from_rgb(0.99, 0.99, 1.0),
            surface_header: Color::from_rgb(0.91, 0.92, 0.94),
            canvas_bg: Color::from_rgb(0.92, 0.93, 0.95),
            grid_line: Color::from_rgb(0.865, 0.878, 0.90),
            grid_line_major: Color::from_rgb(0.80, 0.82, 0.855),
            weekend_cell_bg: Color::from_rgb(0.90, 0.91, 0.93),
            calendar_today_red: Color::from_rgb(0.92, 0.22, 0.20),
            input_bg: Color::from_rgb(1.0, 1.0, 1.0),
            table_header_bg: Color::from_rgb(0.92, 0.93, 0.95),
            border_subtle: Color::from_rgb(0.86, 0.87, 0.89),
            border: Color::from_rgb(0.80, 0.82, 0.85),
            border_strong: Color::from_rgb(0.68, 0.71, 0.75),
            border_focus: Color::from_rgb(0.36, 0.52, 0.78),
            text_primary: Color::from_rgb(0.10, 0.11, 0.13),
            text_secondary: Color::from_rgb(0.24, 0.26, 0.30),
            text_muted: Color::from_rgb(0.40, 0.43, 0.47),
            text_subtle: Color::from_rgb(0.50, 0.53, 0.58),
            button_primary: Color::from_rgb(0.86, 0.88, 0.91),
            button_primary_hover: Color::from_rgb(0.79, 0.82, 0.86),
            button_primary_border: Color::from_rgb(0.68, 0.71, 0.76),
            button_secondary: Color::from_rgb(0.93, 0.94, 0.96),
            button_secondary_hover: Color::from_rgb(0.87, 0.89, 0.92),
            button_secondary_border: Color::from_rgb(0.78, 0.80, 0.84),
            nav_active_bg: Color::from_rgb(0.84, 0.87, 0.91),
            nav_hover_bg: Color::from_rgb(0.89, 0.91, 0.94),
            pill_active_bg: Color::from_rgb(0.82, 0.86, 0.92),
            pill_active_hover: Color::from_rgb(0.76, 0.81, 0.88),
            pill_active_border: Color::from_rgb(0.45, 0.56, 0.72),
            danger_bg: Color::from_rgb(0.98, 0.88, 0.88),
            danger_hover: Color::from_rgb(0.95, 0.78, 0.78),
            danger_border: Color::from_rgb(0.84, 0.48, 0.48),
            danger_text: Color::from_rgb(0.62, 0.14, 0.16),
            accent_bg: Color::from_rgb(0.86, 0.92, 0.99),
            accent_border: Color::from_rgb(0.28, 0.52, 0.84),
            accent_text: Color::from_rgb(0.08, 0.22, 0.44),
            selection: Color::from_rgb(0.76, 0.86, 0.98),
            modal_backdrop: Color::from_rgba(0.0, 0.0, 0.0, 0.30),
        }
    }
}
