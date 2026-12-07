use iced::widget::{Id, Space, button, column, container, scrollable, text, text_input};
use iced::{Background, Border, Color, Element, Fill, Theme};

use crate::components::CalendarView;
use crate::models::Board;
use crate::theme::{Palette, SEMIBOLD_FONT};
use crate::{Message, Page, Planner};

pub const INPUT_ID: &str = "command_palette_input";

#[derive(Debug, Clone)]
pub struct Command {
    pub name: String,
    pub action: Message,
}

pub fn filtered_commands(query: &str, boards: &[Board]) -> Vec<Command> {
    let query_lower = query.to_lowercase();

    let mut commands = vec![
        Command {
            name: String::from("Go to Home"),
            action: Message::Navigate(Page::Home),
        },
        Command {
            name: String::from("Go to Boards"),
            action: Message::Navigate(Page::Boards),
        },
        Command {
            name: String::from("Open Planner (Month View)"),
            action: Message::OpenPlanner(CalendarView::Month),
        },
        Command {
            name: String::from("Open Planner (Today)"),
            action: Message::OpenPlanner(CalendarView::Day),
        },
        Command {
            name: String::from("Open Planner (Year View)"),
            action: Message::OpenPlanner(CalendarView::Year),
        },
        Command {
            name: String::from("Go to Settings"),
            action: Message::Navigate(Page::Settings),
        },
    ];

    for board in boards {
        commands.push(Command {
            name: format!("Open Board: {}", board.name),
            action: Message::OpenBoard(board.id.clone()),
        });
    }

    commands
        .into_iter()
        .filter(|command| command.name.to_lowercase().contains(&query_lower))
        .collect()
}

pub fn command_palette(state: &Planner) -> Element<'_, Message> {
    let radii = state.radii();
    let commands = filtered_commands(&state.command_query, &state.boards);

    let command_list: Element<'_, Message> = if commands.is_empty() {
        container(
            text("No matching commands")
                .size(14)
                .style(|theme: &Theme| text::Style {
                    color: Some(Palette::from_theme(theme).text_muted),
                }),
        )
        .padding([10, 12])
        .into()
    } else {
        let command_buttons = commands.into_iter().enumerate().map(|(index, command)| {
            let is_selected = index == state.command_palette_selected;

            button(text(command.name).size(15))
                .on_press(command.action)
                .width(Fill)
                .padding([10, 12])
                .style(move |theme: &Theme, status| {
                    let p = Palette::from_theme(theme);
                    let background = match (is_selected, status) {
                        (true, button::Status::Hovered | button::Status::Pressed) => {
                            Some(Background::Color(p.pill_active_hover))
                        }
                        (true, _) => Some(Background::Color(p.pill_active_bg)),
                        (false, button::Status::Hovered | button::Status::Pressed) => {
                            Some(Background::Color(p.nav_hover_bg))
                        }
                        (false, _) => None,
                    };

                    let border = if is_selected {
                        Border {
                            color: p.border_strong,
                            width: 1.0,
                            radius: radii.sm.into(),
                        }
                    } else {
                        Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: radii.sm.into(),
                        }
                    };

                    let text_color = if is_selected {
                        p.text_primary
                    } else {
                        p.text_secondary
                    };

                    button::Style {
                        background,
                        text_color,
                        border,
                        ..button::Style::default()
                    }
                })
                .into()
        });

        scrollable(column(command_buttons).spacing(4))
            .height(iced::Length::Shrink)
            .into()
    };

    container(
        column![
            text_input("Search commands or boards...", &state.command_query)
                .id(Id::new(INPUT_ID))
                .on_input(Message::CommandPaletteQueryChanged)
                .padding([10, 12])
                .style(move |theme: &Theme, status| {
                    let p = Palette::from_theme(theme);
                    let border_color = match status {
                        text_input::Status::Focused { .. } => p.border_focus,
                        text_input::Status::Hovered => p.border_strong,
                        text_input::Status::Active | text_input::Status::Disabled => p.border,
                    };
                    text_input::Style {
                        background: Background::Color(p.input_bg),
                        border: Border {
                            color: border_color,
                            width: 1.0,
                            radius: radii.sm.into(),
                        },
                        icon: p.text_muted,
                        placeholder: p.text_subtle,
                        value: p.text_primary,
                        selection: p.selection,
                    }
                }),
            container(Space::new().width(Fill).height(1))
                .width(Fill)
                .style(|theme: &Theme| container::Style {
                    background: Some(Background::Color(Palette::from_theme(theme).border_subtle)),
                    ..Default::default()
                }),
            command_list,
            text("↑/↓ or Ctrl+J/K to navigate  •  Enter to select  •  Esc to close")
                .size(12)
                .font(SEMIBOLD_FONT)
                .style(|theme: &Theme| text::Style {
                    color: Some(Palette::from_theme(theme).text_subtle),
                }),
        ]
        .spacing(10)
        .padding(16),
    )
    .width(500)
    .style(move |theme: &Theme| {
        let p = Palette::from_theme(theme);
        container::Style {
            background: Some(Background::Color(p.surface_elevated)),
            border: Border {
                color: p.border_strong,
                width: 1.0,
                radius: radii.lg.into(),
            },
            ..Default::default()
        }
    })
    .into()
}
