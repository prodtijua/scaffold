use crate::theme::Palette;
use crate::{Message, Planner};
use iced::widget::{button, row, text};
use iced::{Background, Border, Element, Fill, Theme};

pub(crate) fn header(state: &Planner) -> Element<'static, Message> {
    let radii = state.radii();
    row![
        text(state.current_page.title()).size(28).width(Fill),
        button(text("Search commands...   Ctrl + K").size(14))
            .on_press(Message::OpenCommandPalette)
            .padding([10, 16])
            .style(move |theme: &Theme, status| {
                let p = Palette::from_theme(theme);
                let background = match status {
                    button::Status::Hovered | button::Status::Pressed => p.button_secondary_hover,
                    _ => p.button_secondary,
                };

                button::Style {
                    background: Some(Background::Color(background)),
                    text_color: p.text_secondary,
                    border: Border {
                        color: p.border_strong,
                        width: 1.0,
                        radius: radii.sm.into(),
                    },
                    ..button::Style::default()
                }
            })
    ]
    .spacing(20)
    .into()
}
