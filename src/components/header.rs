use crate::theme::{BOLD_FONT, Palette, SEMIBOLD_FONT};
use crate::{Message, Planner};
use iced::alignment::Vertical;
use iced::widget::{button, container, row, text};
use iced::{Background, Border, Element, Fill, Theme};

pub(crate) fn header(state: &Planner) -> Element<'static, Message> {
    let radii = state.radii();
    let kbd_badge = container(
        text("Ctrl + K")
            .size(11)
            .font(SEMIBOLD_FONT)
            .style(|theme: &Theme| text::Style {
                color: Some(Palette::from_theme(theme).text_subtle),
            }),
    )
    .padding([2, 6])
    .style(move |theme: &Theme| {
        let p = Palette::from_theme(theme);
        container::Style {
            background: Some(Background::Color(p.surface)),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: radii.xs.into(),
            },
            ..Default::default()
        }
    });

    row![
        text(state.current_page.title())
            .size(26)
            .font(BOLD_FONT)
            .width(Fill),
        button(
            row![
                text("Search commands...")
                    .size(13)
                    .style(|theme: &Theme| text::Style {
                        color: Some(Palette::from_theme(theme).text_muted),
                    }),
                kbd_badge,
            ]
            .spacing(12)
            .align_y(Vertical::Center),
        )
        .on_press(Message::OpenCommandPalette)
        .padding([7, 12])
        .style(move |theme: &Theme, status| {
            let p = Palette::from_theme(theme);
            let (background, border_color) = match status {
                button::Status::Hovered | button::Status::Pressed => {
                    (p.button_secondary_hover, p.border_strong)
                }
                _ => (p.surface_elevated, p.border),
            };

            button::Style {
                background: Some(Background::Color(background)),
                text_color: p.text_secondary,
                border: Border {
                    color: border_color,
                    width: 1.0,
                    radius: radii.sm.into(),
                },
                ..button::Style::default()
            }
        })
    ]
    .spacing(20)
    .align_y(Vertical::Center)
    .into()
}
