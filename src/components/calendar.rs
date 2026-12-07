use std::time::{SystemTime, UNIX_EPOCH};

use iced::alignment::Vertical;
use iced::widget::{Space, button, column, container, row, text};
use iced::{Background, Border, Element, Fill, Theme};

use crate::Message;
use crate::theme::{CornerRadii, Palette};

const WEEKDAYS_SUN: [(&str, bool); 7] = [
    ("Sun", true),
    ("Mon", false),
    ("Tue", false),
    ("Wed", false),
    ("Thu", false),
    ("Fri", false),
    ("Sat", true),
];

const WEEKDAYS_MON: [(&str, bool); 7] = [
    ("Mon", false),
    ("Tue", false),
    ("Wed", false),
    ("Thu", false),
    ("Fri", false),
    ("Sat", true),
    ("Sun", true),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum WeekStart {
    #[default]
    Sunday,
    Monday,
}

impl WeekStart {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            WeekStart::Sunday => "sunday",
            WeekStart::Monday => "monday",
        }
    }

    pub(crate) fn from_str(s: &str) -> Option<Self> {
        match s.trim() {
            "sunday" => Some(WeekStart::Sunday),
            "monday" => Some(WeekStart::Monday),
            _ => None,
        }
    }

    pub(crate) fn weekdays(self) -> [(&'static str, bool); 7] {
        match self {
            WeekStart::Sunday => WEEKDAYS_SUN,
            WeekStart::Monday => WEEKDAYS_MON,
        }
    }

    pub(crate) fn first_column_offset(self, sunday_based_weekday: u32) -> u32 {
        match self {
            WeekStart::Sunday => sunday_based_weekday,
            WeekStart::Monday => (sunday_based_weekday + 6) % 7,
        }
    }

    pub(crate) fn is_weekend_column(self, col: u32) -> bool {
        match self {
            WeekStart::Sunday => col == 0 || col == 6,
            WeekStart::Monday => col == 5 || col == 6,
        }
    }
}

pub(crate) fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(crate) fn current_date() -> (i32, u32, u32) {
    let days = (current_unix_secs() / 86_400) as i64;
    civil_from_days(days)
}

pub(crate) fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year as i32, m as u32, d as u32)
}

pub(crate) fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y as i64 - 1 } else { y as i64 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = m as u64;
    let d = d as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

pub(crate) fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

pub(crate) fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Returns 0 for Sunday through 6 for Saturday.
pub(crate) fn first_weekday_of_month(year: i32, month: u32) -> u32 {
    let days = days_from_civil(year, month, 1);
    (days + 4).rem_euclid(7) as u32
}

pub(crate) fn month_name(month: u32) -> &'static str {
    match month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "Unknown",
    }
}

pub(crate) fn monthly_calendar(
    year: i32,
    month: u32,
    today: (i32, u32, u32),
    week_start: WeekStart,
    radii: CornerRadii,
) -> Element<'static, Message> {
    let total_days = days_in_month(year, month);
    let start_offset = week_start.first_column_offset(first_weekday_of_month(year, month));

    let header = row![
        text(format!("{} {}", month_name(month), year)).size(22),
        Space::new().width(Fill),
        button(text("← Prev").size(13))
            .on_press(Message::CalendarPrevMonth)
            .padding([8, 12])
            .style(move |theme, status| nav_button_style(theme, status, radii)),
        button(text("Today").size(13))
            .on_press(Message::CalendarToday)
            .padding([8, 12])
            .style(move |theme, status| nav_button_style(theme, status, radii)),
        button(text("Next →").size(13))
            .on_press(Message::CalendarNextMonth)
            .padding([8, 12])
            .style(move |theme, status| nav_button_style(theme, status, radii)),
    ]
    .spacing(8)
    .align_y(Vertical::Center);

    let weekday_headers = row(
        week_start
            .weekdays()
            .into_iter()
            .map(|(day, is_weekend)| {
                container(text(day).size(13).style(move |theme: &Theme| {
                    let p = Palette::from_theme(theme);
                    text::Style {
                        color: Some(if is_weekend {
                            p.weekend_label
                        } else {
                            p.text_muted
                        }),
                    }
                }))
                .width(Fill)
                .center_x(Fill)
                .padding([6, 0])
                .into()
            }),
    )
    .spacing(8);

    let total_cells = start_offset + total_days;
    let weeks = total_cells.div_ceil(7);

    let mut week_rows: Vec<Element<'static, Message>> = Vec::with_capacity(weeks as usize);

    for week in 0..weeks {
        let mut cells: Vec<Element<'static, Message>> = Vec::with_capacity(7);
        for dow in 0..7 {
            let cell_index = week * 7 + dow;
            let is_weekend = week_start.is_weekend_column(dow);
            if cell_index < start_offset || cell_index >= start_offset + total_days {
                cells.push(
                    container(Space::new().width(Fill).height(Fill))
                        .width(Fill)
                        .height(Fill)
                        .style(move |theme: &Theme| {
                            let p = Palette::from_theme(theme);
                            container::Style {
                                background: Some(Background::Color(p.empty_cell_bg)),
                                border: Border {
                                    color: p.border_subtle,
                                    width: 1.0,
                                    radius: radii.sm.into(),
                                },
                                ..Default::default()
                            }
                        })
                        .into(),
                );
            } else {
                let day = cell_index - start_offset + 1;
                let is_today = today == (year, month, day);

                let day_label = text(day.to_string()).size(15).style(move |theme: &Theme| {
                    let p = Palette::from_theme(theme);
                    text::Style {
                        color: Some(if is_today {
                            p.accent_text
                        } else {
                            p.text_primary
                        }),
                    }
                });

                cells.push(
                    container(column![day_label].padding(10))
                        .width(Fill)
                        .height(Fill)
                        .style(move |theme: &Theme| {
                            let p = Palette::from_theme(theme);
                            container::Style {
                                background: Some(Background::Color(if is_today {
                                    p.accent_bg
                                } else if is_weekend {
                                    p.weekend_cell_bg
                                } else {
                                    p.surface_elevated
                                })),
                                border: Border {
                                    color: if is_today { p.accent_border } else { p.border },
                                    width: if is_today { 1.5 } else { 1.0 },
                                    radius: radii.sm.into(),
                                },
                                ..Default::default()
                            }
                        })
                        .into(),
                );
            }
        }
        week_rows.push(row(cells).spacing(8).height(Fill).into());
    }

    container(
        column![
            header,
            weekday_headers,
            column(week_rows).spacing(8).height(Fill),
        ]
        .spacing(12)
        .padding(20)
        .width(Fill)
        .height(Fill),
    )
    .width(Fill)
    .height(Fill)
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

fn nav_button_style(
    theme: &Theme,
    status: button::Status,
    radii: CornerRadii,
) -> button::Style {
    let p = Palette::from_theme(theme);
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => p.button_secondary_hover,
        _ => p.button_secondary,
    };

    button::Style {
        background: Some(Background::Color(background)),
        text_color: p.text_primary,
        border: Border {
            color: p.button_secondary_border,
            width: 1.0,
            radius: radii.sm.into(),
        },
        ..button::Style::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_lengths_and_leap_years_are_accurate() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2025, 2), 28);
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(2026, 1), 31);
        assert_eq!(days_in_month(2026, 4), 30);
        assert_eq!(days_in_month(2026, 12), 31);
    }

    #[test]
    fn civil_date_conversion_and_weekdays() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        // 1970-01-01 was Thursday (4)
        assert_eq!(first_weekday_of_month(1970, 1), 4);
        // 2026-12-01 is Tuesday (2)
        assert_eq!(first_weekday_of_month(2026, 12), 2);
    }

    #[test]
    fn week_start_offsets_and_weekends_align_for_sunday_and_monday() {
        // Sunday start: Sun=0..Sat=6
        assert_eq!(WeekStart::Sunday.first_column_offset(0), 0); // Sunday -> col 0
        assert_eq!(WeekStart::Sunday.first_column_offset(1), 1); // Monday -> col 1
        assert_eq!(WeekStart::Sunday.first_column_offset(6), 6); // Saturday -> col 6
        assert!(WeekStart::Sunday.is_weekend_column(0));
        assert!(!WeekStart::Sunday.is_weekend_column(1));
        assert!(!WeekStart::Sunday.is_weekend_column(5));
        assert!(WeekStart::Sunday.is_weekend_column(6));

        // Monday start: Mon=0..Sat=5, Sun=6
        assert_eq!(WeekStart::Monday.first_column_offset(1), 0); // Monday -> col 0
        assert_eq!(WeekStart::Monday.first_column_offset(2), 1); // Tuesday -> col 1
        assert_eq!(WeekStart::Monday.first_column_offset(6), 5); // Saturday -> col 5
        assert_eq!(WeekStart::Monday.first_column_offset(0), 6); // Sunday -> col 6
        assert!(!WeekStart::Monday.is_weekend_column(0));
        assert!(!WeekStart::Monday.is_weekend_column(4));
        assert!(WeekStart::Monday.is_weekend_column(5));
        assert!(WeekStart::Monday.is_weekend_column(6));
    }
}
