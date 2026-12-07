use crate::theme::{BOLD_FONT, CornerRadii, Palette, SEMIBOLD_FONT};
use crate::{Message, Page};
use iced::widget::{Space, button, column, container, text};
use iced::{Background, Border, Color, Element, Fill, Theme};

pub(crate) fn sidebar(current_page: Page, radii: CornerRadii) -> Element<'static, Message> {
    let divider = container(Space::new().width(Fill).height(1))
        .width(Fill)
        .style(|theme: &Theme| container::Style {
            background: Some(Background::Color(Palette::from_theme(theme).border_subtle)),
            ..Default::default()
        });

    let workspace_section = column![
        container(
            text("WORKSPACE")
                .size(11)
                .font(SEMIBOLD_FONT)
                .style(|theme: &Theme| text::Style {
                    color: Some(Palette::from_theme(theme).text_subtle),
                }),
        )
        .padding([0, 10]),
        nav_button("Home", Page::Home, current_page, radii),
        nav_button("Boards", Page::Boards, current_page, radii),
        nav_button("Planner", Page::Planner, current_page, radii),
    ]
    .spacing(4);

    let preferences_section = column![
        container(
            text("PREFERENCES")
                .size(11)
                .font(SEMIBOLD_FONT)
                .style(|theme: &Theme| text::Style {
                    color: Some(Palette::from_theme(theme).text_subtle),
                }),
        )
        .padding([0, 10]),
        nav_button("Settings", Page::Settings, current_page, radii),
    ]
    .spacing(4);

    container(
        column![
            container(text("Scaffold").size(22).font(BOLD_FONT)).padding([2, 10]),
            divider,
            workspace_section,
            preferences_section,
        ]
        .spacing(16),
    )
    .width(220)
    .height(Fill)
    .padding(16)
    .style(move |theme: &Theme| {
        let p = Palette::from_theme(theme);
        container::Style {
            background: Some(Background::Color(p.surface)),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: radii.lg.into(),
            },
            ..Default::default()
        }
    })
    .into()
}

pub(crate) fn nav_button(
    label: &'static str,
    page: Page,
    current_page: Page,
    radii: CornerRadii,
) -> Element<'static, Message> {
    let is_active = page == current_page;

    let label_text = if is_active {
        text(label).size(14).font(SEMIBOLD_FONT)
    } else {
        text(label).size(14)
    };

    button(label_text)
        .on_press(Message::Navigate(page))
        .padding([8, 10])
        .width(Fill)
        .style(move |theme: &Theme, status| {
            let p = Palette::from_theme(theme);
            let (background, border_color, text_color) = if is_active {
                (Some(Background::Color(p.nav_active_bg)), p.border, p.text_primary)
            } else {
                match status {
                    button::Status::Hovered | button::Status::Pressed => (
                        Some(Background::Color(p.nav_hover_bg)),
                        Color::TRANSPARENT,
                        p.text_primary,
                    ),
                    _ => (None, Color::TRANSPARENT, p.text_secondary),
                }
            };

            button::Style {
                background,
                text_color,
                border: Border {
                    color: border_color,
                    width: if is_active { 1.0 } else { 0.0 },
                    radius: radii.sm.into(),
                },
                ..button::Style::default()
            }
        })
        .into()
}
