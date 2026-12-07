use crate::theme::{CornerRadii, Palette};
use crate::{Message, Page};
use iced::widget::{button, column, container, text};
use iced::{Background, Border, Color, Element, Fill, Theme};

pub(crate) fn sidebar(current_page: Page, radii: CornerRadii) -> Element<'static, Message> {
    container(
        column![
            text("Rustboard").size(24),
            text("Workspace").size(12).style(|theme: &Theme| text::Style {
                color: Some(Palette::from_theme(theme).text_muted),
            }),
            nav_button("Home", Page::Home, current_page, radii),
            nav_button("Boards", Page::Boards, current_page, radii),
            nav_button("Planner", Page::Planner, current_page, radii),
            text("Preferences")
                .size(12)
                .style(|theme: &Theme| text::Style {
                    color: Some(Palette::from_theme(theme).text_muted),
                }),
            nav_button("Settings", Page::Settings, current_page, radii),
        ]
        .spacing(16),
    )
    .width(220)
    .height(Fill)
    .padding(20)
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

    button(text(label).size(15))
        .on_press(Message::Navigate(page))
        .padding([10, 12])
        .width(Fill)
        .style(move |theme: &Theme, status| {
            let p = Palette::from_theme(theme);
            let (background, text_color) = if is_active {
                (Some(Background::Color(p.nav_active_bg)), p.text_primary)
            } else {
                match status {
                    button::Status::Hovered | button::Status::Pressed => {
                        (Some(Background::Color(p.nav_hover_bg)), p.text_primary)
                    }
                    _ => (None, p.text_secondary),
                }
            };

            button::Style {
                background,
                text_color,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: radii.sm.into(),
                },
                ..button::Style::default()
            }
        })
        .into()
}
