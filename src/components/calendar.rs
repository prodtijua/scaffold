use std::time::{SystemTime, UNIX_EPOCH};

use iced::alignment::{Horizontal, Vertical};
use iced::border;
use iced::widget::{Id, Space, button, canvas, column, container, row, scrollable, text};
use iced::{Background, Border, Color, Element, Fill, Point, Rectangle, Renderer, Theme, mouse};

use crate::Message;
use crate::theme::{BOLD_FONT, CornerRadii, Palette, SEMIBOLD_FONT};

pub(crate) const DAY_TIMELINE_SCROLLABLE_ID: &str = "planner_day_timeline_scroll";

const HOUR_HEIGHT: f32 = 60.0;
const TIMELINE_TOP_PAD: f32 = 16.0;
const TIMELINE_BOTTOM_PAD: f32 = 20.0;
const TIME_GUTTER_WIDTH: f32 = 76.0;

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
pub(crate) enum CalendarView {
    #[default]
    Month,
    Day,
    Year,
}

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

#[cfg(unix)]
fn local_datetime_now() -> Option<(i32, u32, u32, u32, u32)> {
    #[repr(C)]
    struct Tm {
        tm_sec: i32,
        tm_min: i32,
        tm_hour: i32,
        tm_mday: i32,
        tm_mon: i32,
        tm_year: i32,
        tm_wday: i32,
        tm_yday: i32,
        tm_isdst: i32,
        tm_gmtoff: isize,
        tm_zone: *const std::ffi::c_char,
    }

    unsafe extern "C" {
        fn localtime_r(timep: *const i64, result: *mut Tm) -> *mut Tm;
    }

    let secs = current_unix_secs() as i64;
    let mut tm = std::mem::MaybeUninit::<Tm>::zeroed();
    let ptr = unsafe { localtime_r(&secs, tm.as_mut_ptr()) };
    if ptr.is_null() {
        return None;
    }
    let tm = unsafe { tm.assume_init() };
    Some((
        tm.tm_year + 1900,
        (tm.tm_mon + 1) as u32,
        tm.tm_mday as u32,
        tm.tm_hour as u32,
        tm.tm_min as u32,
    ))
}

#[cfg(not(unix))]
fn local_datetime_now() -> Option<(i32, u32, u32, u32, u32)> {
    None
}

pub(crate) fn current_date() -> (i32, u32, u32) {
    if let Some((y, m, d, _, _)) = local_datetime_now() {
        return (y, m, d);
    }
    let days = (current_unix_secs() / 86_400) as i64;
    civil_from_days(days)
}

/// Returns minutes since local midnight (0..1440).
pub(crate) fn current_time_minutes() -> u32 {
    if let Some((_, _, _, hour, min)) = local_datetime_now() {
        return (hour.min(23) * 60 + min.min(59)).min(1439);
    }
    ((current_unix_secs() % 86_400) / 60) as u32
}

pub(crate) fn day_timeline_scroll_y(current_time_mins: u32) -> f32 {
    let y = TIMELINE_TOP_PAD + (current_time_mins as f32 / 60.0) * HOUR_HEIGHT;
    (y - 180.0).max(0.0)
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

pub(crate) fn shift_date(year: i32, month: u32, day: u32, delta_days: i64) -> (i32, u32, u32) {
    let days = days_from_civil(year, month, day) + delta_days;
    civil_from_days(days)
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
pub(crate) fn weekday_of_date(year: i32, month: u32, day: u32) -> u32 {
    let days = days_from_civil(year, month, day);
    (days + 4).rem_euclid(7) as u32
}

/// Returns 0 for Sunday through 6 for Saturday.
pub(crate) fn first_weekday_of_month(year: i32, month: u32) -> u32 {
    weekday_of_date(year, month, 1)
}

pub(crate) fn weekday_name(weekday: u32) -> &'static str {
    match weekday {
        0 => "Sunday",
        1 => "Monday",
        2 => "Tuesday",
        3 => "Wednesday",
        4 => "Thursday",
        5 => "Friday",
        6 => "Saturday",
        _ => "Unknown",
    }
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

pub(crate) fn month_short_name(month: u32) -> &'static str {
    match month {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        12 => "Dec",
        _ => "???",
    }
}

pub(crate) fn format_hour_label(hour: u32) -> String {
    match hour % 24 {
        0 => String::from("12 AM"),
        1..=11 => format!("{} AM", hour % 24),
        12 => String::from("12 PM"),
        h => format!("{} PM", h - 12),
    }
}

pub(crate) fn format_time_12h(minutes_since_midnight: u32) -> String {
    let clamped = minutes_since_midnight.min(1439);
    let hour24 = clamped / 60;
    let minute = clamped % 60;
    let suffix = if hour24 < 12 { "AM" } else { "PM" };
    let hour12 = match hour24 % 12 {
        0 => 12,
        h => h,
    };
    format!("{}:{:02} {}", hour12, minute, suffix)
}

fn prev_month(year: i32, month: u32) -> (i32, u32) {
    if month <= 1 {
        (year - 1, 12)
    } else {
        (year, month - 1)
    }
}

fn next_month(year: i32, month: u32) -> (i32, u32) {
    if month >= 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    }
}

pub(crate) fn today_widget(
    today: (i32, u32, u32),
    radii: CornerRadii,
) -> Element<'static, Message> {
    let (year, month, day) = today;
    let weekday = weekday_name(weekday_of_date(year, month, day)).to_uppercase();

    container(
        column![
            text(weekday)
                .size(12)
                .font(BOLD_FONT)
                .style(|theme: &Theme| text::Style {
                    color: Some(Palette::from_theme(theme).calendar_today_red),
                }),
            text(day.to_string()).size(34).font(BOLD_FONT),
            text(format!("{} {}", month_name(month), year))
                .size(14)
                .style(|theme: &Theme| text::Style {
                    color: Some(Palette::from_theme(theme).text_muted),
                }),
        ]
        .spacing(4)
        .padding(18),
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

fn view_mode_switcher(
    active_view: CalendarView,
    radii: CornerRadii,
) -> Element<'static, Message> {
    let seg_radius = radii.xs;
    container(
        row![
            button(text("Day").size(13).font(SEMIBOLD_FONT))
                .on_press(Message::SetCalendarView(CalendarView::Day))
                .padding([5, 14])
                .style(move |theme, status| {
                    segmented_tab_style(
                        theme,
                        status,
                        active_view == CalendarView::Day,
                        border::Radius {
                            top_left: seg_radius,
                            bottom_left: seg_radius,
                            top_right: 0.0,
                            bottom_right: 0.0,
                        },
                    )
                }),
            button(text("Month").size(13).font(SEMIBOLD_FONT))
                .on_press(Message::SetCalendarView(CalendarView::Month))
                .padding([5, 14])
                .style(move |theme, status| {
                    segmented_tab_style(
                        theme,
                        status,
                        active_view == CalendarView::Month,
                        border::Radius::from(0.0),
                    )
                }),
            button(text("Year").size(13).font(SEMIBOLD_FONT))
                .on_press(Message::SetCalendarView(CalendarView::Year))
                .padding([5, 14])
                .style(move |theme, status| {
                    segmented_tab_style(
                        theme,
                        status,
                        active_view == CalendarView::Year,
                        border::Radius {
                            top_left: 0.0,
                            bottom_left: 0.0,
                            top_right: seg_radius,
                            bottom_right: seg_radius,
                        },
                    )
                }),
        ]
        .spacing(1)
        .align_y(Vertical::Center),
    )
    .style(move |theme: &Theme| {
        let p = Palette::from_theme(theme);
        container::Style {
            background: Some(Background::Color(p.border)),
            border: Border {
                color: p.border_strong,
                width: 1.0,
                radius: seg_radius.into(),
            },
            ..Default::default()
        }
    })
    .into()
}

fn nav_segmented_controls(
    prev_msg: Message,
    today_msg: Message,
    next_msg: Message,
    radii: CornerRadii,
) -> Element<'static, Message> {
    let seg_radius = radii.xs;
    container(
        row![
            button(text("‹").size(16).font(SEMIBOLD_FONT))
                .on_press(prev_msg)
                .padding([4, 11])
                .style(move |theme, status| {
                    segmented_button_style(
                        theme,
                        status,
                        border::Radius {
                            top_left: seg_radius,
                            bottom_left: seg_radius,
                            top_right: 0.0,
                            bottom_right: 0.0,
                        },
                    )
                }),
            button(text("Today").size(13).font(SEMIBOLD_FONT))
                .on_press(today_msg)
                .padding([5, 13])
                .style(move |theme, status| {
                    segmented_button_style(theme, status, border::Radius::from(0.0))
                }),
            button(text("›").size(16).font(SEMIBOLD_FONT))
                .on_press(next_msg)
                .padding([4, 11])
                .style(move |theme, status| {
                    segmented_button_style(
                        theme,
                        status,
                        border::Radius {
                            top_left: 0.0,
                            bottom_left: 0.0,
                            top_right: seg_radius,
                            bottom_right: seg_radius,
                        },
                    )
                }),
        ]
        .spacing(1)
        .align_y(Vertical::Center),
    )
    .style(move |theme: &Theme| {
        let p = Palette::from_theme(theme);
        container::Style {
            background: Some(Background::Color(p.border)),
            border: Border {
                color: p.border_strong,
                width: 1.0,
                radius: seg_radius.into(),
            },
            ..Default::default()
        }
    })
    .into()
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
    let (prev_y, prev_m) = prev_month(year, month);
    let prev_total_days = days_in_month(prev_y, prev_m);
    let (next_y, next_m) = next_month(year, month);

    // macOS Calendar-style header: bold Month + lighter Year on left, Day|Month center, < | Today | > right
    let title = row![
        text(month_name(month)).size(26).font(BOLD_FONT),
        text(year.to_string())
            .size(26)
            .style(|theme: &Theme| text::Style {
                color: Some(Palette::from_theme(theme).text_secondary),
            }),
    ]
    .spacing(8)
    .align_y(Vertical::Center);

    let header = container(
        row![
            title,
            Space::new().width(Fill),
            view_mode_switcher(CalendarView::Month, radii),
            Space::new().width(Fill),
            nav_segmented_controls(
                Message::CalendarPrevMonth,
                Message::CalendarToday,
                Message::CalendarNextMonth,
                radii,
            ),
        ]
        .spacing(12)
        .align_y(Vertical::Center),
    )
    .width(Fill)
    .padding([16, 20]);

    // Right-aligned weekday headers matching macOS Calendar column layout
    let weekday_headers = row(
        week_start
            .weekdays()
            .into_iter()
            .map(|(day, is_weekend)| {
                container(
                    text(day)
                        .size(12)
                        .font(SEMIBOLD_FONT)
                        .style(move |theme: &Theme| {
                            let p = Palette::from_theme(theme);
                            text::Style {
                                color: Some(if is_weekend {
                                    p.text_subtle
                                } else {
                                    p.text_muted
                                }),
                            }
                        }),
                )
                .width(Fill)
                .align_x(Horizontal::Right)
                .padding([6, 10])
                .into()
            }),
    )
    .spacing(1);

    let total_cells = start_offset + total_days;
    let weeks = total_cells.div_ceil(7);

    let mut week_rows: Vec<Element<'static, Message>> = Vec::with_capacity(weeks as usize);

    for week in 0..weeks {
        let mut cells: Vec<Element<'static, Message>> = Vec::with_capacity(7);
        for dow in 0..7 {
            let cell_index = week * 7 + dow;
            let is_weekend = week_start.is_weekend_column(dow);

            let (cell_year, cell_month, day, in_current_month) = if cell_index < start_offset {
                let d = prev_total_days - (start_offset - 1 - cell_index);
                (prev_y, prev_m, d, false)
            } else if cell_index >= start_offset + total_days {
                let d = cell_index - (start_offset + total_days) + 1;
                (next_y, next_m, d, false)
            } else {
                let d = cell_index - start_offset + 1;
                (year, month, d, true)
            };

            let is_today = today == (cell_year, cell_month, day);

            let day_badge: Element<'static, Message> = if is_today {
                let circle = container(
                    text(day.to_string())
                        .size(13)
                        .font(BOLD_FONT)
                        .style(|_theme: &Theme| text::Style {
                            color: Some(Color::WHITE),
                        }),
                )
                .center_x(24)
                .center_y(24)
                .style(|theme: &Theme| container::Style {
                    background: Some(Background::Color(
                        Palette::from_theme(theme).calendar_today_red,
                    )),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 12.0.into(),
                    },
                    ..Default::default()
                });

                if day == 1 {
                    row![
                        text(month_short_name(cell_month))
                            .size(13)
                            .font(SEMIBOLD_FONT)
                            .style(|theme: &Theme| text::Style {
                                color: Some(Palette::from_theme(theme).text_secondary),
                            }),
                        circle,
                    ]
                    .spacing(4)
                    .align_y(Vertical::Center)
                    .into()
                } else {
                    circle.into()
                }
            } else {
                let label = if day == 1 {
                    format!("{} {}", month_short_name(cell_month), day)
                } else {
                    day.to_string()
                };

                container(text(label).size(13).style(move |theme: &Theme| {
                    let p = Palette::from_theme(theme);
                    let color = if !in_current_month {
                        p.text_subtle
                    } else if is_weekend {
                        p.text_secondary
                    } else {
                        p.text_primary
                    };
                    text::Style { color: Some(color) }
                }))
                .height(24)
                .align_y(Vertical::Center)
                .padding([0, 4])
                .into()
            };

            let cell_top = row![Space::new().width(Fill), day_badge].align_y(Vertical::Center);

            cells.push(
                button(column![cell_top].padding([6, 8]).width(Fill).height(Fill))
                    .on_press(Message::SelectCalendarDay(cell_year, cell_month, day))
                    .width(Fill)
                    .height(Fill)
                    .padding(0)
                    .style(move |theme: &Theme, status| {
                        let p = Palette::from_theme(theme);
                        let bg = match status {
                            button::Status::Hovered | button::Status::Pressed => p.nav_hover_bg,
                            _ => {
                                if is_weekend {
                                    p.weekend_cell_bg
                                } else {
                                    p.surface_elevated
                                }
                            }
                        };
                        button::Style {
                            background: Some(Background::Color(bg)),
                            text_color: p.text_primary,
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: 0.0.into(),
                            },
                            ..button::Style::default()
                        }
                    })
                    .into(),
            );
        }
        week_rows.push(row(cells).spacing(1).height(Fill).into());
    }

    let grid_divider = container(Space::new().width(Fill).height(1))
        .width(Fill)
        .style(|theme: &Theme| container::Style {
            background: Some(Background::Color(Palette::from_theme(theme).border)),
            ..Default::default()
        });

    let calendar_grid = container(column(week_rows).spacing(1).height(Fill))
        .width(Fill)
        .height(Fill)
        .style(|theme: &Theme| container::Style {
            background: Some(Background::Color(Palette::from_theme(theme).border)),
            ..Default::default()
        });

    container(
        column![header, weekday_headers, grid_divider, calendar_grid]
            .width(Fill)
            .height(Fill),
    )
    .width(Fill)
    .height(Fill)
    .clip(true)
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

pub(crate) fn daily_calendar(
    selected_day: (i32, u32, u32),
    today: (i32, u32, u32),
    current_time_mins: u32,
    radii: CornerRadii,
) -> Element<'static, Message> {
    let (year, month, day) = selected_day;
    let is_today = selected_day == today;
    let weekday = weekday_name(weekday_of_date(year, month, day));

    let title_block = column![
        row![
            text(format!("{} {}", month_name(month), day))
                .size(26)
                .font(BOLD_FONT),
            text(year.to_string())
                .size(26)
                .style(|theme: &Theme| text::Style {
                    color: Some(Palette::from_theme(theme).text_secondary),
                }),
        ]
        .spacing(8)
        .align_y(Vertical::Center),
        row![
            text(weekday)
                .size(13)
                .font(SEMIBOLD_FONT)
                .style(move |theme: &Theme| {
                    let p = Palette::from_theme(theme);
                    text::Style {
                        color: Some(if is_today {
                            p.calendar_today_red
                        } else {
                            p.text_muted
                        }),
                    }
                }),
            text(if is_today {
                format!("•  {}", format_time_12h(current_time_mins))
            } else {
                String::new()
            })
            .size(13)
            .style(|theme: &Theme| text::Style {
                color: Some(Palette::from_theme(theme).text_subtle),
            }),
        ]
        .spacing(8)
        .align_y(Vertical::Center),
    ]
    .spacing(2);

    let header = container(
        row![
            title_block,
            Space::new().width(Fill),
            view_mode_switcher(CalendarView::Day, radii),
            Space::new().width(Fill),
            nav_segmented_controls(
                Message::CalendarPrevDay,
                Message::CalendarToday,
                Message::CalendarNextDay,
                radii,
            ),
        ]
        .spacing(12)
        .align_y(Vertical::Center),
    )
    .width(Fill)
    .padding([14, 20]);

    let divider = container(Space::new().width(Fill).height(1))
        .width(Fill)
        .style(|theme: &Theme| container::Style {
            background: Some(Background::Color(Palette::from_theme(theme).border)),
            ..Default::default()
        });

    let timeline_height = 24.0 * HOUR_HEIGHT + TIMELINE_TOP_PAD + TIMELINE_BOTTOM_PAD;
    let timeline_canvas = canvas(DayTimelineCanvas {
        is_today,
        current_time_mins,
    })
    .width(Fill)
    .height(timeline_height);

    let timeline_scroll = scrollable(timeline_canvas)
        .id(Id::new(DAY_TIMELINE_SCROLLABLE_ID))
        .width(Fill)
        .height(Fill);

    let timeline_body = container(timeline_scroll)
        .width(Fill)
        .height(Fill)
        .style(|theme: &Theme| container::Style {
            background: Some(Background::Color(
                Palette::from_theme(theme).surface_elevated,
            )),
            ..Default::default()
        });

    container(column![header, divider, timeline_body].width(Fill).height(Fill))
        .width(Fill)
        .height(Fill)
        .clip(true)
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

pub(crate) fn yearly_calendar(
    year: i32,
    today: (i32, u32, u32),
    week_start: WeekStart,
    radii: CornerRadii,
) -> Element<'static, Message> {
    let header = container(
        row![
            text(year.to_string()).size(26).font(BOLD_FONT),
            Space::new().width(Fill),
            view_mode_switcher(CalendarView::Year, radii),
            Space::new().width(Fill),
            nav_segmented_controls(
                Message::CalendarPrevYear,
                Message::CalendarToday,
                Message::CalendarNextYear,
                radii,
            ),
        ]
        .spacing(12)
        .align_y(Vertical::Center),
    )
    .width(Fill)
    .padding([16, 20]);

    let divider = container(Space::new().width(Fill).height(1))
        .width(Fill)
        .style(|theme: &Theme| container::Style {
            background: Some(Background::Color(Palette::from_theme(theme).border)),
            ..Default::default()
        });

    let mut grid_rows: Vec<Element<'static, Message>> = Vec::with_capacity(3);
    for row_idx in 0..3 {
        let mut month_cards: Vec<Element<'static, Message>> = Vec::with_capacity(4);
        for col_idx in 0..4 {
            let month = (row_idx * 4 + col_idx + 1) as u32;
            month_cards.push(mini_month_card(year, month, today, week_start, radii));
        }
        grid_rows.push(row(month_cards).spacing(14).width(Fill).into());
    }

    let body = container(
        scrollable(column(grid_rows).spacing(14).padding(18).width(Fill))
            .width(Fill)
            .height(Fill),
    )
    .width(Fill)
    .height(Fill)
    .style(|theme: &Theme| container::Style {
        background: Some(Background::Color(
            Palette::from_theme(theme).surface_elevated,
        )),
        ..Default::default()
    });

    container(column![header, divider, body].width(Fill).height(Fill))
        .width(Fill)
        .height(Fill)
        .clip(true)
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

fn mini_month_card(
    year: i32,
    month: u32,
    today: (i32, u32, u32),
    week_start: WeekStart,
    radii: CornerRadii,
) -> Element<'static, Message> {
    let is_current_month = today.0 == year && today.1 == month;
    let total_days = days_in_month(year, month);
    let start_offset = week_start.first_column_offset(first_weekday_of_month(year, month));

    let title = text(month_name(month))
        .size(14)
        .font(BOLD_FONT)
        .style(move |theme: &Theme| {
            let p = Palette::from_theme(theme);
            text::Style {
                color: Some(if is_current_month {
                    p.calendar_today_red
                } else {
                    p.text_primary
                }),
            }
        });

    let weekday_initials = row(week_start.weekdays().into_iter().map(|(day, is_weekend)| {
        let initial = day.chars().next().unwrap_or(' ').to_string();
        container(
            text(initial)
                .size(10)
                .font(SEMIBOLD_FONT)
                .style(move |theme: &Theme| {
                    let p = Palette::from_theme(theme);
                    text::Style {
                        color: Some(if is_weekend {
                            p.text_subtle
                        } else {
                            p.text_muted
                        }),
                    }
                }),
        )
        .center_x(Fill)
        .into()
    }))
    .spacing(2);

    let mut week_rows: Vec<Element<'static, Message>> = Vec::with_capacity(6);
    for week in 0..6 {
        let mut cells: Vec<Element<'static, Message>> = Vec::with_capacity(7);
        for dow in 0..7 {
            let cell_index = week * 7 + dow;
            let is_weekend = week_start.is_weekend_column(dow);
            if cell_index < start_offset || cell_index >= start_offset + total_days {
                cells.push(Space::new().width(Fill).height(18).into());
            } else {
                let day = cell_index - start_offset + 1;
                let is_today = today == (year, month, day);
                if is_today {
                    let badge = container(
                        text(day.to_string())
                            .size(10)
                            .font(BOLD_FONT)
                            .style(|_theme: &Theme| text::Style {
                                color: Some(Color::WHITE),
                            }),
                    )
                    .center_x(18)
                    .center_y(18)
                    .style(|theme: &Theme| container::Style {
                        background: Some(Background::Color(
                            Palette::from_theme(theme).calendar_today_red,
                        )),
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: 9.0.into(),
                        },
                        ..Default::default()
                    });
                    cells.push(container(badge).center_x(Fill).center_y(18).into());
                } else {
                    cells.push(
                        container(text(day.to_string()).size(10.5).style(
                            move |theme: &Theme| {
                                let p = Palette::from_theme(theme);
                                text::Style {
                                    color: Some(if is_weekend {
                                        p.text_muted
                                    } else {
                                        p.text_primary
                                    }),
                                }
                            },
                        ))
                        .center_x(Fill)
                        .center_y(18)
                        .into(),
                    );
                }
            }
        }
        week_rows.push(row(cells).spacing(2).into());
    }

    button(
        column![title, weekday_initials, column(week_rows).spacing(2)]
            .spacing(6)
            .padding(12)
            .width(Fill),
    )
    .on_press(Message::SelectCalendarMonth(year, month))
    .width(Fill)
    .padding(0)
    .style(move |theme: &Theme, status| {
        let p = Palette::from_theme(theme);
        let (background, border_color) = match status {
            button::Status::Hovered | button::Status::Pressed => {
                (p.nav_hover_bg, p.border_strong)
            }
            _ => (p.surface, p.border_subtle),
        };
        button::Style {
            background: Some(Background::Color(background)),
            text_color: p.text_primary,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: radii.md.into(),
            },
            ..button::Style::default()
        }
    })
    .into()
}

struct DayTimelineCanvas {
    is_today: bool,
    current_time_mins: u32,
}

impl canvas::Program<Message> for DayTimelineCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let p = Palette::from_theme(theme);
        let width = bounds.width;
        let height = bounds.height;

        let now_y = TIMELINE_TOP_PAD + (self.current_time_mins as f32 / 60.0) * HOUR_HEIGHT;

        // Vertical separator between time gutter and day column
        let gutter_x = TIME_GUTTER_WIDTH.round() + 0.5;
        let gutter_line = canvas::Path::line(Point::new(gutter_x, 0.0), Point::new(gutter_x, height));
        frame.stroke(
            &gutter_line,
            canvas::Stroke::default()
                .with_color(p.border)
                .with_width(1.0),
        );

        // Hour and half-hour horizontal lines
        let mut hour_builder = canvas::path::Builder::new();
        let mut half_hour_builder = canvas::path::Builder::new();

        for hour in 0..=24 {
            let y = (TIMELINE_TOP_PAD + hour as f32 * HOUR_HEIGHT).round() + 0.5;
            hour_builder.move_to(Point::new(gutter_x, y));
            hour_builder.line_to(Point::new(width, y));

            if hour < 24 {
                let half_y = (TIMELINE_TOP_PAD + (hour as f32 + 0.5) * HOUR_HEIGHT).round() + 0.5;
                half_hour_builder.move_to(Point::new(gutter_x, half_y));
                half_hour_builder.line_to(Point::new(width, half_y));
            }
        }

        frame.stroke(
            &half_hour_builder.build(),
            canvas::Stroke::default()
                .with_color(p.grid_line)
                .with_width(1.0),
        );
        frame.stroke(
            &hour_builder.build(),
            canvas::Stroke::default()
                .with_color(p.border_subtle)
                .with_width(1.0),
        );

        // Hour labels in the left gutter (hide any label overlapped by the current-time pill)
        for hour in 0..24 {
            let y = TIMELINE_TOP_PAD + hour as f32 * HOUR_HEIGHT;
            if self.is_today && (y - now_y).abs() < 14.0 {
                continue;
            }
            frame.fill_text(canvas::Text {
                content: format_hour_label(hour),
                position: Point::new(TIME_GUTTER_WIDTH - 10.0, y),
                color: p.text_subtle,
                size: 11.0.into(),
                font: SEMIBOLD_FONT,
                align_x: text::Alignment::Right,
                align_y: Vertical::Center,
                ..canvas::Text::default()
            });
        }

        // macOS Calendar current-time crimson indicator line + dot + time pill
        if self.is_today {
            let line_y = now_y.round() + 0.5;

            // Crimson pill in the left gutter
            let pill_h = 18.0;
            let pill_w = 64.0;
            let pill_x = (TIME_GUTTER_WIDTH - pill_w - 6.0).max(4.0);
            let pill_y = now_y - pill_h * 0.5;
            let pill_path = canvas::Path::rounded_rectangle(
                Point::new(pill_x, pill_y),
                iced::Size::new(pill_w, pill_h),
                (pill_h * 0.5).into(),
            );
            frame.fill(&pill_path, p.calendar_today_red);

            frame.fill_text(canvas::Text {
                content: format_time_12h(self.current_time_mins),
                position: Point::new(pill_x + pill_w * 0.5, now_y),
                color: Color::WHITE,
                size: 10.5.into(),
                font: BOLD_FONT,
                align_x: text::Alignment::Center,
                align_y: Vertical::Center,
                ..canvas::Text::default()
            });

            // Dot on the gutter divider
            let dot = canvas::Path::circle(Point::new(gutter_x, line_y), 3.5);
            frame.fill(&dot, p.calendar_today_red);

            // Crisp crimson line across the day column
            let now_line = canvas::Path::line(Point::new(gutter_x, line_y), Point::new(width, line_y));
            frame.stroke(
                &now_line,
                canvas::Stroke::default()
                    .with_color(p.calendar_today_red)
                    .with_width(1.5),
            );
        }

        vec![frame.into_geometry()]
    }
}

fn segmented_tab_style(
    theme: &Theme,
    status: button::Status,
    is_active: bool,
    radius: border::Radius,
) -> button::Style {
    let p = Palette::from_theme(theme);
    let background = if is_active {
        match status {
            button::Status::Hovered | button::Status::Pressed => p.pill_active_hover,
            _ => p.pill_active_bg,
        }
    } else {
        match status {
            button::Status::Hovered | button::Status::Pressed => p.button_secondary_hover,
            _ => p.surface_elevated,
        }
    };

    button::Style {
        background: Some(Background::Color(background)),
        text_color: if is_active {
            p.text_primary
        } else {
            p.text_secondary
        },
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius,
        },
        ..button::Style::default()
    }
}

fn segmented_button_style(
    theme: &Theme,
    status: button::Status,
    radius: border::Radius,
) -> button::Style {
    let p = Palette::from_theme(theme);
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => p.button_secondary_hover,
        _ => p.surface_elevated,
    };

    button::Style {
        background: Some(Background::Color(background)),
        text_color: p.text_primary,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius,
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
        assert_eq!(weekday_name(weekday_of_date(1970, 1, 1)), "Thursday");
        // 2026-12-01 is Tuesday (2), 2026-12-07 is Monday (1)
        assert_eq!(first_weekday_of_month(2026, 12), 2);
        assert_eq!(weekday_of_date(2026, 12, 7), 1);
        assert_eq!(weekday_name(weekday_of_date(2026, 12, 7)), "Monday");
    }

    #[test]
    fn prev_and_next_month_wrap_years() {
        assert_eq!(prev_month(2026, 1), (2025, 12));
        assert_eq!(prev_month(2026, 6), (2026, 5));
        assert_eq!(next_month(2026, 12), (2027, 1));
        assert_eq!(next_month(2026, 6), (2026, 7));
    }

    #[test]
    fn shift_date_crosses_months_and_leap_years() {
        assert_eq!(shift_date(2026, 12, 31, 1), (2027, 1, 1));
        assert_eq!(shift_date(2026, 1, 1, -1), (2025, 12, 31));
        assert_eq!(shift_date(2024, 2, 28, 1), (2024, 2, 29));
        assert_eq!(shift_date(2024, 2, 29, 1), (2024, 3, 1));
        assert_eq!(shift_date(2026, 2, 28, 1), (2026, 3, 1));
    }

    #[test]
    fn time_formatting_matches_12_hour_clock() {
        assert_eq!(format_hour_label(0), "12 AM");
        assert_eq!(format_hour_label(9), "9 AM");
        assert_eq!(format_hour_label(12), "12 PM");
        assert_eq!(format_hour_label(15), "3 PM");
        assert_eq!(format_hour_label(23), "11 PM");

        assert_eq!(format_time_12h(0), "12:00 AM");
        assert_eq!(format_time_12h(65), "1:05 AM");
        assert_eq!(format_time_12h(12 * 60), "12:00 PM");
        assert_eq!(format_time_12h(15 * 60 + 43), "3:43 PM");
        assert_eq!(format_time_12h(23 * 60 + 59), "11:59 PM");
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
