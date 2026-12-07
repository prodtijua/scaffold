use std::cell::Cell;

use iced::advanced::graphics::geometry::Renderer as GeometryRenderer;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Renderer as _};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget, overlay};
use iced::alignment::{Horizontal, Vertical};
use iced::border;
use iced::widget::{
    Space, button, canvas, checkbox, column, container, image as image_widget, mouse_area, opaque,
    row, scrollable, slider, stack, text, text_editor, text_input,
};
use iced::{
    Background, Border, Color, ContentFit, Element, Event, Fill, Length, Point, Rectangle,
    Renderer, Size, Theme, Vector, mouse, window,
};

use crate::models::{BlockContent, BlockSide, Board, CanvasBlock, Connection, ConnectionStyle};
use crate::theme::{CornerRadii, Palette};
use crate::{CanvasDrag, GRID_SIZE, Message, Page, Planner, snap_to_grid};

const PORT_MARGIN: f32 = 16.0;
const PORT_SPAN: f32 = 30.0;
const GRID_MAJOR_EVERY: i32 = 5;

const CONNECTION_COLORS: &[(&str, [f32; 3])] = &[
    ("Gray", [0.72, 0.72, 0.72]),
    ("Blue", [0.38, 0.65, 0.92]),
    ("Green", [0.42, 0.76, 0.48]),
    ("Amber", [0.90, 0.68, 0.30]),
    ("Red", [0.88, 0.42, 0.46]),
    ("Purple", [0.72, 0.54, 0.86]),
];

pub(crate) fn board_canvas<'a>(state: &'a Planner, board: &'a Board) -> Element<'a, Message> {
    let zoom = board.zoom;
    let zoom_percent = (zoom * 100.0).round() as i32;
    let radii = state.radii();
    let snap_active = board.snap_to_grid;

    let snap_toggle = button(text(if snap_active { "Snap: On" } else { "Snap: Off" }).size(13))
        .on_press(Message::ToggleSnapToGrid)
        .padding([6, 11])
        .style(move |theme, status| {
            if snap_active {
                active_pill_button_style(theme, status, radii)
            } else {
                secondary_toolbar_button_style(theme, status, radii)
            }
        });

    let top_bar = container(
        row![
            button(text("← Boards").size(14))
                .on_press(Message::Navigate(Page::Boards))
                .padding([8, 12])
                .style(move |t, s| secondary_toolbar_button_style(t, s, radii)),
            text(&board.name).size(18),
            button(text("Rename").size(12))
                .on_press(Message::RequestRenameBoard(board.id.clone()))
                .padding([5, 10])
                .style(move |t, s| secondary_toolbar_button_style(t, s, radii)),
            Space::new().width(Fill),
            button(text("+ Text Block").size(14))
                .on_press(Message::AddTextBlock)
                .padding([8, 14])
                .style(move |t, s| toolbar_button_style(t, s, radii)),
            button(text("+ To-Do List").size(14))
                .on_press(Message::AddTodoBlock)
                .padding([8, 14])
                .style(move |t, s| toolbar_button_style(t, s, radii)),
            button(text("+ Table").size(14))
                .on_press(Message::AddTableBlock)
                .padding([8, 14])
                .style(move |t, s| toolbar_button_style(t, s, radii)),
            button(text("+ Image").size(14))
                .on_press(Message::RequestAddImageBlock)
                .padding([8, 14])
                .style(move |t, s| toolbar_button_style(t, s, radii)),
            Space::new().width(8),
            snap_toggle,
            Space::new().width(4),
            button(text("-").size(14))
                .on_press(Message::ZoomOut)
                .padding([6, 11])
                .style(move |t, s| secondary_toolbar_button_style(t, s, radii)),
            text(format!("{}%", zoom_percent))
                .size(13)
                .style(|theme: &Theme| text::Style {
                    color: Some(Palette::from_theme(theme).text_secondary),
                }),
            button(text("+").size(14))
                .on_press(Message::ZoomIn)
                .padding([6, 11])
                .style(move |t, s| secondary_toolbar_button_style(t, s, radii)),
            button(text("Reset View").size(13))
                .on_press(Message::ResetCanvasView)
                .padding([6, 11])
                .style(move |t, s| secondary_toolbar_button_style(t, s, radii)),
        ]
        .spacing(10)
        .align_y(Vertical::Center),
    )
    .width(Fill)
    .padding([10, 14])
    .style(move |theme: &Theme| {
        let p = Palette::from_theme(theme);
        container::Style {
            background: Some(Background::Color(p.surface)),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: radii.md.into(),
            },
            ..Default::default()
        }
    });

    let selected_connection = state
        .selected_connection_id
        .as_deref()
        .and_then(|id| board.connections.iter().find(|c| c.id == id));

    let sub_bar: Option<Element<'a, Message>> = if state.pending_connection.is_some() {
        Some(
            container(
                row![
                    text("Connecting: click a + port on any side of another block (Esc to cancel)")
                        .size(13)
                        .style(|theme: &Theme| text::Style {
                            color: Some(Palette::from_theme(theme).accent_text),
                        }),
                    Space::new().width(Fill),
                    button(text("Cancel").size(13))
                        .on_press(Message::CancelPendingConnection)
                        .padding([5, 10])
                        .style(move |t, s| secondary_toolbar_button_style(t, s, radii)),
                ]
                .spacing(10)
                .align_y(Vertical::Center),
            )
            .width(Fill)
            .padding([8, 14])
            .style(move |theme: &Theme| {
                let p = Palette::from_theme(theme);
                container::Style {
                    background: Some(Background::Color(p.accent_bg)),
                    border: Border {
                        color: p.accent_border,
                        width: 1.0,
                        radius: radii.md.into(),
                    },
                    ..Default::default()
                }
            })
            .into(),
        )
    } else {
        selected_connection.map(|conn| connection_inspector_bar(conn, radii))
    };

    let mut blocks_meta: Vec<BlockRect<'a>> = Vec::with_capacity(board.blocks.len());
    let mut children: Vec<Element<'a, Message>> = if board.blocks.is_empty() {
        vec![
            container(
                text("Use the top bar to add Text or To-Do blocks  •  Hover a block to connect sides  •  Drag canvas to pan  •  Scroll to zoom")
                    .size(14)
                    .style(|theme: &Theme| text::Style {
                        color: Some(Palette::from_theme(theme).text_subtle),
                    }),
            )
            .width(Fill)
            .height(Fill)
            .center_x(Fill)
            .center_y(Fill)
            .into(),
        ]
    } else {
        Vec::with_capacity(board.blocks.len())
    };

    for block in &board.blocks {
        let screen_x = block.x * zoom + board.pan_x;
        let screen_y = block.y * zoom + board.pan_y;
        let (screen_w, screen_h) = match &block.content {
            BlockContent::Image {
                natural_width,
                natural_height,
                ..
            } => {
                let aspect = (*natural_width).max(1) as f32 / (*natural_height).max(1) as f32;
                let w = (block.width * zoom).max(24.0);
                (w, (w / aspect).max(24.0))
            }
            _ => (
                (block.width * zoom).max(120.0),
                (block.height * zoom).max(90.0),
            ),
        };

        blocks_meta.push(BlockRect {
            id: block.id.as_str(),
            screen_x: screen_x - PORT_MARGIN,
            screen_y: screen_y - PORT_MARGIN,
            total_w: screen_w + PORT_MARGIN * 2.0,
            total_h: screen_h + PORT_MARGIN * 2.0,
        });
        children.push(render_block_with_ports(
            state, block, zoom, screen_w, screen_h,
        ));
    }

    let viewport_widget = Element::new(BoardViewport {
        board,
        selected_connection_id: state.selected_connection_id.as_deref(),
        pending_connection: state
            .pending_connection
            .as_ref()
            .map(|(id, side)| (id.as_str(), *side)),
        active_drag: state.canvas_drag.as_ref(),
        connections_revision: state.connections_revision,
        blocks: blocks_meta,
        children,
    });

    let canvas_viewport = container(viewport_widget)
        .width(Fill)
        .height(Fill)
        .clip(true)
        .style(move |theme: &Theme| {
            let p = Palette::from_theme(theme);
            container::Style {
                background: Some(Background::Color(p.canvas_bg)),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: radii.lg.into(),
                },
                ..Default::default()
            }
        });

    let mut page_col = column![top_bar].spacing(10).width(Fill).height(Fill);
    if let Some(bar) = sub_bar {
        page_col = page_col.push(bar);
    }
    page_col.push(canvas_viewport).into()
}

fn connection_inspector_bar<'a>(
    conn: &'a Connection,
    radii: CornerRadii,
) -> Element<'a, Message> {
    let color_swatches = row(CONNECTION_COLORS.iter().map(|(_label, rgb)| {
        let swatch_color = Color::from_rgb(rgb[0], rgb[1], rgb[2]);
        let is_active = (conn.color[0] - rgb[0]).abs() < 0.02
            && (conn.color[1] - rgb[1]).abs() < 0.02
            && (conn.color[2] - rgb[2]).abs() < 0.02;

        button(Space::new().width(14).height(14))
            .on_press(Message::SetConnectionColor(*rgb))
            .padding(2)
            .style(move |theme: &Theme, _status| {
                let p = Palette::from_theme(theme);
                button::Style {
                    background: Some(Background::Color(swatch_color)),
                    border: Border {
                        color: if is_active {
                            p.text_primary
                        } else {
                            p.border_strong
                        },
                        width: if is_active { 2.0 } else { 1.0 },
                        radius: 9.0.into(),
                    },
                    ..button::Style::default()
                }
            })
            .into()
    }))
    .spacing(6)
    .align_y(Vertical::Center);

    let style_btn = |label: &'static str, style_val: ConnectionStyle| {
        let is_active = conn.style == style_val;
        button(text(label).size(12))
            .on_press(Message::SetConnectionStyle(style_val))
            .padding([5, 10])
            .style(move |theme, status| {
                if is_active {
                    active_pill_button_style(theme, status, radii)
                } else {
                    secondary_toolbar_button_style(theme, status, radii)
                }
            })
    };

    let arrow_active = conn.has_arrow;
    let arrow_btn = button(text(if arrow_active { "Arrow: On" } else { "Arrow: Off" }).size(12))
        .on_press(Message::ToggleConnectionArrow)
        .padding([5, 10])
        .style(move |theme, status| {
            if arrow_active {
                active_pill_button_style(theme, status, radii)
            } else {
                secondary_toolbar_button_style(theme, status, radii)
            }
        });

    container(
        row![
            text("Connection")
                .size(13)
                .style(|theme: &Theme| text::Style {
                    color: Some(Palette::from_theme(theme).text_secondary),
                }),
            color_swatches,
            Space::new().width(6),
            style_btn("Solid", ConnectionStyle::Solid),
            style_btn("Dotted", ConnectionStyle::Dotted),
            style_btn("Gaps", ConnectionStyle::Dashed),
            arrow_btn,
            Space::new().width(6),
            text("Curve")
                .size(12)
                .style(|theme: &Theme| text::Style {
                    color: Some(Palette::from_theme(theme).text_muted),
                }),
            slider(-1.0..=1.5, conn.curvature, Message::SetConnectionCurvature)
                .step(0.05_f32)
                .width(110),
            button(text("Straight").size(12))
                .on_press(Message::SetConnectionCurvature(0.0))
                .padding([5, 8])
                .style(move |t, s| secondary_toolbar_button_style(t, s, radii)),
            Space::new().width(Fill),
            button(text("Delete").size(12))
                .on_press(Message::DeleteSelectedConnection)
                .padding([5, 10])
                .style(move |t, s| danger_toolbar_button_style(t, s, radii)),
            button(text("×").size(14))
                .on_press(Message::DeselectConnection)
                .padding([4, 8])
                .style(move |t, s| subtle_icon_button_style(t, s, radii)),
        ]
        .spacing(8)
        .align_y(Vertical::Center),
    )
    .width(Fill)
    .padding([8, 14])
    .style(move |theme: &Theme| {
        let p = Palette::from_theme(theme);
        container::Style {
            background: Some(Background::Color(p.surface)),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: radii.md.into(),
            },
            ..Default::default()
        }
    })
    .into()
}

fn render_block_with_ports<'a>(
    state: &'a Planner,
    block: &'a CanvasBlock,
    zoom: f32,
    screen_w: f32,
    screen_h: f32,
) -> Element<'a, Message> {
    let is_hovered = state.hovered_block_id.as_deref() == Some(block.id.as_str());
    let has_pending = state.pending_connection.is_some();
    let show_ports = is_hovered || has_pending;
    let radii = state.radii();
    let tab_radius = radii.xs.clamp(3.0, 7.0);

    let port_widget = |side: BlockSide| -> Element<'a, Message> {
        let is_source = matches!(
            &state.pending_connection,
            Some((src_id, src_side)) if src_id == &block.id && *src_side == side
        );

        let (w, h) = match side {
            BlockSide::Top | BlockSide::Bottom => (PORT_SPAN, PORT_MARGIN),
            BlockSide::Left | BlockSide::Right => (PORT_MARGIN, PORT_SPAN),
        };

        if show_ports || is_source {
            let radius = match side {
                BlockSide::Top => border::Radius {
                    top_left: tab_radius,
                    top_right: tab_radius,
                    bottom_right: 0.0,
                    bottom_left: 0.0,
                },
                BlockSide::Bottom => border::Radius {
                    top_left: 0.0,
                    top_right: 0.0,
                    bottom_right: tab_radius,
                    bottom_left: tab_radius,
                },
                BlockSide::Left => border::Radius {
                    top_left: tab_radius,
                    top_right: 0.0,
                    bottom_right: 0.0,
                    bottom_left: tab_radius,
                },
                BlockSide::Right => border::Radius {
                    top_left: 0.0,
                    top_right: tab_radius,
                    bottom_right: tab_radius,
                    bottom_left: 0.0,
                },
            };

            let label = container(text("+").size(13))
                .width(Fill)
                .height(Fill)
                .center_x(Fill)
                .center_y(Fill);

            button(label)
                .on_press(Message::ClickBlockPort(block.id.clone(), side))
                .width(w)
                .height(h)
                .padding(0)
                .style(move |theme: &Theme, status| {
                    let p = Palette::from_theme(theme);
                    let (background, border_color, text_color) = if is_source {
                        (p.accent_bg, p.accent_border, p.accent_text)
                    } else {
                        match status {
                            button::Status::Hovered | button::Status::Pressed => (
                                p.button_primary_hover,
                                p.border_focus,
                                p.text_primary,
                            ),
                            _ => (p.button_secondary, p.border, p.text_secondary),
                        }
                    };

                    button::Style {
                        background: Some(Background::Color(background)),
                        text_color,
                        border: Border {
                            color: border_color,
                            width: 1.0,
                            radius,
                        },
                        ..button::Style::default()
                    }
                })
                .into()
        } else {
            Space::new().width(w).height(h).into()
        }
    };

    let top_port = container(port_widget(BlockSide::Top))
        .width(screen_w + PORT_MARGIN * 2.0)
        .height(PORT_MARGIN)
        .align_x(Horizontal::Center)
        .align_y(Vertical::Bottom);

    let bottom_port = container(port_widget(BlockSide::Bottom))
        .width(screen_w + PORT_MARGIN * 2.0)
        .height(PORT_MARGIN)
        .align_x(Horizontal::Center)
        .align_y(Vertical::Top);

    let left_port = container(port_widget(BlockSide::Left))
        .width(PORT_MARGIN)
        .height(screen_h)
        .align_x(Horizontal::Right)
        .align_y(Vertical::Center);

    let right_port = container(port_widget(BlockSide::Right))
        .width(PORT_MARGIN)
        .height(screen_h)
        .align_x(Horizontal::Left)
        .align_y(Vertical::Center);

    let block_card = opaque(render_block(state, block, zoom, screen_w, screen_h));

    let middle_row = row![left_port, block_card, right_port].height(screen_h);

    let layout = column![top_port, middle_row, bottom_port]
        .width(screen_w + PORT_MARGIN * 2.0)
        .height(screen_h + PORT_MARGIN * 2.0);

    mouse_area(layout)
        .on_enter(Message::HoverBlock(Some(block.id.clone())))
        .on_exit(Message::HoverBlockExit(block.id.clone()))
        .into()
}

fn render_block<'a>(
    state: &'a Planner,
    block: &'a CanvasBlock,
    zoom: f32,
    screen_w: f32,
    screen_h: f32,
) -> Element<'a, Message> {
    if let BlockContent::Image { .. } = &block.content {
        return render_image_block(state, block, screen_w, screen_h);
    }

    let radii = state.radii();
    let is_dragging_this = matches!(
        &state.canvas_drag,
        Some(CanvasDrag::MoveBlock { block_id, .. }) if block_id == &block.id
    );

    let kind_label = match &block.content {
        BlockContent::Text { .. } => "Text",
        BlockContent::TodoList { .. } => "To-Do",
        BlockContent::Table { .. } => "Table",
        BlockContent::Image { .. } => "Image",
    };

    let small_size = (12.0 * zoom).clamp(9.0, 20.0);
    let title_size = (15.0 * zoom).clamp(10.0, 26.0);
    let body_size = (14.0 * zoom).clamp(10.0, 24.0);
    let checkbox_size = (16.0 * zoom).clamp(12.0, 24.0);

    let drag_handle = mouse_area(
        container(
            row![
                text("⋮⋮")
                    .size(small_size)
                    .style(|theme: &Theme| text::Style {
                        color: Some(Palette::from_theme(theme).text_subtle),
                    }),
                text(kind_label)
                    .size(small_size)
                    .style(|theme: &Theme| text::Style {
                        color: Some(Palette::from_theme(theme).text_muted),
                    }),
            ]
            .spacing(6)
            .align_y(Vertical::Center),
        )
        .width(Fill)
        .padding([6, 10]),
    )
    .on_press(Message::StartDragBlock(block.id.clone()))
    .interaction(if is_dragging_this {
        mouse::Interaction::Grabbing
    } else {
        mouse::Interaction::Grab
    });

    let header_bar = container(
        row![
            drag_handle,
            button(text("×").size(14))
                .on_press(Message::DeleteBlock(block.id.clone()))
                .padding([3, 8])
                .style(move |t, s| danger_icon_button_style(t, s, radii)),
        ]
        .spacing(4)
        .align_y(Vertical::Center),
    )
    .width(Fill)
    .style(move |theme: &Theme| {
        let p = Palette::from_theme(theme);
        container::Style {
            background: Some(Background::Color(p.surface_header)),
            border: Border {
                color: p.border,
                width: 0.0,
                radius: radii.md.into(),
            },
            ..Default::default()
        }
    });

    let body: Element<'a, Message> = match &block.content {
        BlockContent::Text { title, .. } => {
            let block_id_title = block.id.clone();
            let block_id_editor = block.id.clone();

            let editor_element: Element<'a, Message> =
                if let Some(content) = state.text_editors.get(&block.id) {
                    text_editor(content)
                        .placeholder("Write something...")
                        .on_action(move |action| {
                            Message::TextBlockAction(block_id_editor.clone(), action)
                        })
                        .size(body_size)
                        .padding(8)
                        .height(Fill)
                        .style(move |t, s| block_editor_style(t, s, radii))
                        .into()
                } else {
                    Space::new().height(Fill).into()
                };

            column![
                text_input("Note title...", title)
                    .on_input(move |val| Message::UpdateBlockTitle(block_id_title.clone(), val))
                    .size(title_size)
                    .padding([6, 8])
                    .style(move |t, s| block_input_style(t, s, radii)),
                editor_element,
            ]
            .spacing(8)
            .padding([8, 10])
            .height(Fill)
            .into()
        }
        BlockContent::TodoList {
            title,
            items,
            draft,
        } => {
            let block_id_title = block.id.clone();
            let block_id_draft = block.id.clone();
            let block_id_submit = block.id.clone();
            let block_id_add = block.id.clone();

            let item_rows = items.iter().map(|item| {
                let b_toggle = block.id.clone();
                let i_toggle = item.id.clone();
                let b_text = block.id.clone();
                let i_text = item.id.clone();
                let b_del = block.id.clone();
                let i_del = item.id.clone();

                row![
                    checkbox(item.done)
                        .on_toggle(move |done| {
                            Message::ToggleTodoItem(b_toggle.clone(), i_toggle.clone(), done)
                        })
                        .size(checkbox_size)
                        .style(checkbox::secondary),
                    text_input("Task...", &item.text)
                        .on_input(move |val| {
                            Message::UpdateTodoItemText(b_text.clone(), i_text.clone(), val)
                        })
                        .size(body_size)
                        .padding([4, 6])
                        .width(Fill)
                        .style(move |t, s| block_input_style(t, s, radii)),
                    button(text("×").size(12))
                        .on_press(Message::DeleteTodoItem(b_del, i_del))
                        .padding([2, 6])
                        .style(move |t, s| subtle_icon_button_style(t, s, radii)),
                ]
                .spacing(6)
                .align_y(Vertical::Center)
                .into()
            });

            let items_list = scrollable(column(item_rows).spacing(6))
                .width(Fill)
                .height(Fill);

            let add_row = row![
                text_input("Add a task...", draft)
                    .on_input(move |val| Message::UpdateTodoDraft(block_id_draft.clone(), val))
                    .on_submit(Message::AddTodoItem(block_id_submit))
                    .size(body_size)
                    .padding([6, 8])
                    .width(Fill)
                    .style(move |t, s| block_input_style(t, s, radii)),
                button(text("+").size(14))
                    .on_press(Message::AddTodoItem(block_id_add))
                    .padding([5, 10])
                    .style(move |t, s| toolbar_button_style(t, s, radii)),
            ]
            .spacing(6)
            .align_y(Vertical::Center);

            column![
                text_input("To-Do List...", title)
                    .on_input(move |val| Message::UpdateBlockTitle(block_id_title.clone(), val))
                    .size(title_size)
                    .padding([6, 8])
                    .style(move |t, s| block_input_style(t, s, radii)),
                items_list,
                add_row,
            ]
            .spacing(8)
            .padding([8, 10])
            .height(Fill)
            .into()
        }
        BlockContent::Table {
            title,
            headers,
            rows,
        } => {
            let block_id_title = block.id.clone();
            let block_id_add_row = block.id.clone();
            let block_id_add_col = block.id.clone();
            let can_delete_col = headers.len() > 1;
            let can_delete_row = rows.len() > 1;

            let mut header_cells: Vec<Element<'a, Message>> = headers
                .iter()
                .enumerate()
                .map(|(col_idx, heading)| {
                    let b_id = block.id.clone();
                    let input = text_input("Heading...", heading)
                        .on_input(move |val| {
                            Message::UpdateTableHeader(b_id.clone(), col_idx, val)
                        })
                        .size(body_size)
                        .padding([5, 6])
                        .width(Fill)
                        .style(move |t, s| table_header_input_style(t, s, radii));

                    if can_delete_col {
                        let b_del = block.id.clone();
                        row![
                            input,
                            button(text("×").size(11))
                                .on_press(Message::DeleteTableColumn(b_del, col_idx))
                                .padding([2, 5])
                                .style(move |t, s| subtle_icon_button_style(t, s, radii)),
                        ]
                        .spacing(2)
                        .width(Fill)
                        .align_y(Vertical::Center)
                        .into()
                    } else {
                        input.into()
                    }
                })
                .collect();

            if can_delete_row {
                header_cells.push(Space::new().width(22).into());
            }

            let header_row = row(header_cells).spacing(4).align_y(Vertical::Center);

            let data_rows = rows.iter().enumerate().map(|(row_idx, row_vals)| {
                let mut cells: Vec<Element<'a, Message>> = row_vals
                    .iter()
                    .enumerate()
                    .map(|(col_idx, cell)| {
                        let b_id = block.id.clone();
                        text_input("", cell)
                            .on_input(move |val| {
                                Message::UpdateTableCell(b_id.clone(), row_idx, col_idx, val)
                            })
                            .size(body_size)
                            .padding([4, 6])
                            .width(Fill)
                            .style(move |t, s| block_input_style(t, s, radii))
                            .into()
                    })
                    .collect();

                if can_delete_row {
                    let b_del = block.id.clone();
                    cells.push(
                        button(text("×").size(12))
                            .on_press(Message::DeleteTableRow(b_del, row_idx))
                            .padding([2, 6])
                            .style(move |t, s| subtle_icon_button_style(t, s, radii))
                            .into(),
                    );
                }

                row(cells).spacing(4).align_y(Vertical::Center).into()
            });

            let controls = row![
                text_input("Table title...", title)
                    .on_input(move |val| Message::UpdateBlockTitle(block_id_title.clone(), val))
                    .size(title_size)
                    .padding([6, 8])
                    .width(Fill)
                    .style(move |t, s| block_input_style(t, s, radii)),
                button(text("+ Row").size(12))
                    .on_press(Message::AddTableRow(block_id_add_row))
                    .padding([5, 8])
                    .style(move |t, s| secondary_toolbar_button_style(t, s, radii)),
                button(text("+ Col").size(12))
                    .on_press(Message::AddTableColumn(block_id_add_col))
                    .padding([5, 8])
                    .style(move |t, s| secondary_toolbar_button_style(t, s, radii)),
            ]
            .spacing(6)
            .align_y(Vertical::Center);

            let table_body = scrollable(column(data_rows).spacing(4))
                .width(Fill)
                .height(Fill);

            column![controls, header_row, table_body]
                .spacing(6)
                .padding([8, 10])
                .height(Fill)
                .into()
        }
        BlockContent::Image { .. } => Space::new().into(),
    };

    let resize_handle = row![
        Space::new().width(Fill),
        mouse_area(
            container(
                text("◢")
                    .size(11)
                    .style(|theme: &Theme| text::Style {
                        color: Some(Palette::from_theme(theme).text_subtle),
                    }),
            )
            .padding([2, 6]),
        )
        .on_press(Message::StartResizeBlock(block.id.clone()))
        .interaction(mouse::Interaction::ResizingDiagonallyDown),
    ];

    container(
        column![header_bar, body, resize_handle]
            .width(Fill)
            .height(Fill),
    )
    .width(screen_w)
    .height(screen_h)
    .clip(true)
    .style(move |theme: &Theme| {
        let p = Palette::from_theme(theme);
        container::Style {
            background: Some(Background::Color(p.surface_elevated)),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: radii.md.into(),
            },
            ..Default::default()
        }
    })
    .into()
}

fn render_image_block<'a>(
    state: &'a Planner,
    block: &'a CanvasBlock,
    screen_w: f32,
    screen_h: f32,
) -> Element<'a, Message> {
    let is_dragging_this = matches!(
        &state.canvas_drag,
        Some(CanvasDrag::MoveBlock { block_id, .. }) if block_id == &block.id
    );
    let is_resizing_this = matches!(
        &state.canvas_drag,
        Some(CanvasDrag::ResizeBlock { block_id, .. }) if block_id == &block.id
    );
    let show_controls =
        state.hovered_block_id.as_deref() == Some(block.id.as_str()) || is_resizing_this;

    let image_content: Element<'a, Message> = if let Some(handle) = state.image_handles.get(&block.id)
    {
        image_widget(handle.clone())
            .width(Fill)
            .height(Fill)
            .content_fit(ContentFit::Fill)
            .into()
    } else {
        container(
            text("Image not found")
                .size(13)
                .style(|theme: &Theme| text::Style {
                    color: Some(Palette::from_theme(theme).text_muted),
                }),
        )
        .width(Fill)
        .height(Fill)
        .center_x(Fill)
        .center_y(Fill)
        .style(|theme: &Theme| container::Style {
            background: Some(Background::Color(Palette::from_theme(theme).surface)),
            ..Default::default()
        })
        .into()
    };

    let draggable_image: Element<'a, Message> = mouse_area(image_content)
        .on_press(Message::StartDragBlock(block.id.clone()))
        .interaction(if is_dragging_this {
            mouse::Interaction::Grabbing
        } else {
            mouse::Interaction::Grab
        })
        .into();

    let content: Element<'a, Message> = if show_controls {
        let top_controls = row![
            Space::new().width(Fill),
            button(text("×").size(13))
                .on_press(Message::DeleteBlock(block.id.clone()))
                .padding([2, 7])
                .style(floating_danger_button_style),
        ]
        .padding([6, 6]);

        let bottom_controls = row![
            Space::new().width(Fill),
            mouse_area(
                container(
                    text("◢")
                        .size(12)
                        .style(|theme: &Theme| text::Style {
                            color: Some(Palette::from_theme(theme).text_primary),
                        }),
                )
                .padding([2, 5])
                .style(|theme: &Theme| {
                    let p = Palette::from_theme(theme);
                    container::Style {
                        background: Some(Background::Color(Color::from_rgba(
                            p.surface.r,
                            p.surface.g,
                            p.surface.b,
                            0.78,
                        ))),
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: 4.0.into(),
                        },
                        ..Default::default()
                    }
                }),
            )
            .on_press(Message::StartResizeBlock(block.id.clone()))
            .interaction(mouse::Interaction::ResizingDiagonallyDown),
        ]
        .padding([4, 4]);

        let overlay = column![
            top_controls,
            Space::new().height(Fill),
            bottom_controls,
        ]
        .width(Fill)
        .height(Fill);

        stack![draggable_image, overlay].into()
    } else {
        draggable_image
    };

    container(content)
        .width(screen_w)
        .height(screen_h)
        .clip(true)
        .into()
}

fn floating_danger_button_style(theme: &Theme, status: button::Status) -> button::Style {
    let p = Palette::from_theme(theme);
    let (background, text_color) = match status {
        button::Status::Hovered | button::Status::Pressed => (p.danger_hover, p.danger_text),
        _ => (
            Color::from_rgba(p.surface.r, p.surface.g, p.surface.b, 0.80),
            p.text_primary,
        ),
    };

    button::Style {
        background: Some(Background::Color(background)),
        text_color,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 6.0.into(),
        },
        ..button::Style::default()
    }
}

struct BlockRect<'a> {
    id: &'a str,
    screen_x: f32,
    screen_y: f32,
    total_w: f32,
    total_h: f32,
}

#[derive(Debug, Default)]
enum LocalDrag {
    #[default]
    None,
    Pan {
        start_cursor: Point,
        offset: Vector,
    },
    MoveBlock {
        block_id: String,
        start_cursor: Point,
        offset: Vector,
    },
    ResizeBlock {
        block_id: String,
        last_cursor: Point,
        pending_delta: Vector,
    },
}

struct ViewportState {
    drag: LocalDrag,
    last_press_pos: Option<Point>,
    connections_cache: canvas::Cache,
    cached_revision: Cell<u64>,
    cached_moving_block: Cell<Option<usize>>,
}

impl Default for ViewportState {
    fn default() -> Self {
        Self {
            drag: LocalDrag::None,
            last_press_pos: None,
            connections_cache: canvas::Cache::default(),
            cached_revision: Cell::new(u64::MAX),
            cached_moving_block: Cell::new(None),
        }
    }
}

struct BoardViewport<'a> {
    board: &'a Board,
    selected_connection_id: Option<&'a str>,
    pending_connection: Option<(&'a str, BlockSide)>,
    active_drag: Option<&'a CanvasDrag>,
    connections_revision: u64,
    blocks: Vec<BlockRect<'a>>,
    children: Vec<Element<'a, Message>>,
}

impl Widget<Message, Theme, Renderer> for BoardViewport<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ViewportState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ViewportState::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<ViewportState>();
        match (&state.drag, self.active_drag) {
            (
                LocalDrag::MoveBlock { block_id, .. },
                Some(CanvasDrag::MoveBlock {
                    block_id: active_id,
                    ..
                }),
            ) if block_id == active_id => {}
            (
                LocalDrag::ResizeBlock { block_id, .. },
                Some(CanvasDrag::ResizeBlock {
                    block_id: active_id,
                    ..
                }),
            ) if block_id == active_id => {}
            (LocalDrag::Pan { .. }, _) => {}
            _ => {
                state.drag = LocalDrag::None;
            }
        }
        tree.diff_children(&self.children);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let size = limits.resolve(Length::Fill, Length::Fill, Size::ZERO);

        if self.blocks.is_empty() {
            let children = if let Some(child) = self.children.first_mut() {
                let node = child.as_widget_mut().layout(
                    &mut tree.children[0],
                    renderer,
                    &layout::Limits::new(Size::ZERO, size),
                );
                vec![node]
            } else {
                Vec::new()
            };
            return layout::Node::with_children(size, children);
        }

        let mut nodes = Vec::with_capacity(self.children.len());
        for ((child, child_tree), meta) in self
            .children
            .iter_mut()
            .zip(tree.children.iter_mut())
            .zip(self.blocks.iter())
        {
            let child_limits = layout::Limits::new(
                Size::ZERO,
                Size::new(meta.total_w, meta.total_h),
            );
            let node = child
                .as_widget_mut()
                .layout(child_tree, renderer, &child_limits)
                .move_to(Point::new(meta.screen_x, meta.screen_y));
            nodes.push(node);
        }

        layout::Node::with_children(size, nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            for ((child, child_tree), child_layout) in self
                .children
                .iter_mut()
                .zip(tree.children.iter_mut())
                .zip(layout.children())
            {
                child
                    .as_widget_mut()
                    .operate(child_tree, child_layout, renderer, operation);
            }
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<ViewportState>();
        let bounds = layout.bounds();
        let clipped_viewport = bounds.intersection(viewport).unwrap_or(bounds);

        // 1. Handle local panning directly without triggering view()/layout().
        if let LocalDrag::Pan {
            start_cursor,
            offset,
        } = &mut state.drag
        {
            match event {
                Event::Mouse(mouse::Event::CursorMoved { position }) => {
                    *offset = *position - *start_cursor;
                    shell.capture_event();
                    shell.request_redraw();
                    return;
                }
                Event::Mouse(mouse::Event::ButtonReleased(
                    mouse::Button::Left | mouse::Button::Middle,
                ))
                | Event::Window(window::Event::Unfocused) => {
                    let final_offset = *offset;
                    state.drag = LocalDrag::None;
                    if final_offset.x.abs() > f32::EPSILON || final_offset.y.abs() > f32::EPSILON {
                        shell.publish(Message::CommitCanvasPan(final_offset.x, final_offset.y));
                    }
                    shell.capture_event();
                    shell.request_redraw();
                    return;
                }
                Event::Mouse(_) => return,
                _ => {}
            }
        }

        // 2. Handle active block move locally without triggering view()/layout().
        if let Some(CanvasDrag::MoveBlock { block_id, .. }) = self.active_drag {
            match event {
                Event::Mouse(mouse::Event::CursorMoved { position }) => {
                    match &mut state.drag {
                        LocalDrag::MoveBlock {
                            block_id: active_id,
                            start_cursor,
                            offset,
                        } if active_id == block_id => {
                            *offset = *position - *start_cursor;
                        }
                        _ => {
                            let origin = state.last_press_pos.unwrap_or(*position);
                            state.drag = LocalDrag::MoveBlock {
                                block_id: block_id.clone(),
                                start_cursor: origin,
                                offset: *position - origin,
                            };
                        }
                    }
                    shell.capture_event();
                    shell.request_redraw();
                    return;
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                | Event::Window(window::Event::Unfocused) => {
                    let final_offset = match std::mem::take(&mut state.drag) {
                        LocalDrag::MoveBlock { offset, .. } => offset,
                        _ => Vector::ZERO,
                    };
                    shell.publish(Message::CommitBlockMove(
                        block_id.clone(),
                        final_offset.x,
                        final_offset.y,
                    ));
                    shell.capture_event();
                    shell.request_redraw();
                    return;
                }
                Event::Mouse(_) => return,
                _ => {}
            }
        }

        // 3. Handle active block resize coalesced to redraw frames.
        if let Some(CanvasDrag::ResizeBlock { block_id, .. }) = self.active_drag {
            match event {
                Event::Mouse(mouse::Event::CursorMoved { position }) => {
                    match &mut state.drag {
                        LocalDrag::ResizeBlock {
                            block_id: active_id,
                            last_cursor,
                            pending_delta,
                        } if active_id == block_id => {
                            *pending_delta = *pending_delta + (*position - *last_cursor);
                            *last_cursor = *position;
                        }
                        _ => {
                            let origin = state.last_press_pos.unwrap_or(*position);
                            state.drag = LocalDrag::ResizeBlock {
                                block_id: block_id.clone(),
                                last_cursor: *position,
                                pending_delta: *position - origin,
                            };
                        }
                    }
                    shell.capture_event();
                    shell.request_redraw();
                    return;
                }
                Event::Window(window::Event::RedrawRequested(_)) => {
                    if let LocalDrag::ResizeBlock { pending_delta, .. } = &mut state.drag {
                        if pending_delta.x.abs() > f32::EPSILON
                            || pending_delta.y.abs() > f32::EPSILON
                        {
                            let delta = std::mem::replace(pending_delta, Vector::ZERO);
                            shell.publish(Message::ResizeBlockBy(
                                block_id.clone(),
                                delta.x,
                                delta.y,
                            ));
                        }
                    }
                    return;
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                | Event::Window(window::Event::Unfocused) => {
                    if let LocalDrag::ResizeBlock { pending_delta, .. } =
                        std::mem::take(&mut state.drag)
                    {
                        if pending_delta.x.abs() > f32::EPSILON
                            || pending_delta.y.abs() > f32::EPSILON
                        {
                            shell.publish(Message::ResizeBlockBy(
                                block_id.clone(),
                                pending_delta.x,
                                pending_delta.y,
                            ));
                        }
                    }
                    shell.publish(Message::EndCanvasDrag);
                    shell.capture_event();
                    shell.request_redraw();
                    return;
                }
                Event::Mouse(_) => return,
                _ => {}
            }
        }

        // 4. Middle-click anywhere on the canvas starts panning immediately.
        if matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle))
        ) {
            if let Some(pos) = cursor.position_over(bounds) {
                state.drag = LocalDrag::Pan {
                    start_cursor: pos,
                    offset: Vector::ZERO,
                };
                if self.selected_connection_id.is_some() {
                    shell.publish(Message::DeselectConnection);
                }
                shell.capture_event();
                shell.request_redraw();
                return;
            }
        }

        if matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
        ) {
            state.last_press_pos = cursor.position();
        }

        // 5. Forward events to blocks in reverse z-order with occlusion (levitation).
        let is_over = cursor.is_over(bounds);
        let mut child_cursor = cursor;

        if !self.blocks.is_empty() {
            for ((child, child_tree), child_layout) in self
                .children
                .iter_mut()
                .rev()
                .zip(tree.children.iter_mut().rev())
                .zip(layout.children().rev())
            {
                child.as_widget_mut().update(
                    child_tree,
                    event,
                    child_layout,
                    child_cursor,
                    renderer,
                    clipboard,
                    shell,
                    &clipped_viewport,
                );

                if shell.is_event_captured() {
                    return;
                }

                if is_over && !child_cursor.is_levitating() {
                    let interaction = child.as_widget().mouse_interaction(
                        child_tree,
                        child_layout,
                        child_cursor,
                        &clipped_viewport,
                        renderer,
                    );

                    if interaction != mouse::Interaction::None {
                        child_cursor = child_cursor.levitate();
                    }
                }
            }
        }

        // 6. Canvas-level interactions when no block captured the event.
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = child_cursor.position_over(bounds) {
                    let local_pos = Point::new(pos.x - bounds.x, pos.y - bounds.y);
                    if let Some(conn) = hit_test_connection(self.board, local_pos) {
                        shell.publish(Message::SelectConnection(conn.id.clone()));
                        shell.capture_event();
                        return;
                    }

                    state.drag = LocalDrag::Pan {
                        start_cursor: pos,
                        offset: Vector::ZERO,
                    };
                    if self.selected_connection_id.is_some() {
                        shell.publish(Message::DeselectConnection);
                    }
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if cursor.is_over(bounds) {
                    shell.publish(Message::ZoomCanvas(*delta));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. })
                if self.pending_connection.is_some() =>
            {
                shell.request_redraw();
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<ViewportState>();

        match (&state.drag, self.active_drag) {
            (LocalDrag::Pan { .. } | LocalDrag::MoveBlock { .. }, _)
            | (_, Some(CanvasDrag::Pan { .. } | CanvasDrag::MoveBlock { .. })) => {
                return mouse::Interaction::Grabbing;
            }
            (LocalDrag::ResizeBlock { .. }, _) | (_, Some(CanvasDrag::ResizeBlock { .. })) => {
                return mouse::Interaction::ResizingDiagonallyDown;
            }
            _ => {}
        }

        let bounds = layout.bounds();
        let Some(pos) = cursor.position_over(bounds) else {
            return mouse::Interaction::None;
        };
        let clipped_viewport = bounds.intersection(viewport).unwrap_or(bounds);

        if !self.blocks.is_empty() {
            for ((child, child_tree), child_layout) in self
                .children
                .iter()
                .rev()
                .zip(tree.children.iter().rev())
                .zip(layout.children().rev())
            {
                if child_layout.bounds().contains(pos) {
                    let interaction = child.as_widget().mouse_interaction(
                        child_tree,
                        child_layout,
                        cursor,
                        &clipped_viewport,
                        renderer,
                    );
                    if interaction != mouse::Interaction::None {
                        return interaction;
                    }
                }
            }
        }

        let local_pos = Point::new(pos.x - bounds.x, pos.y - bounds.y);
        if hit_test_connection(self.board, local_pos).is_some() {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::Grab
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clipped_viewport) = bounds.intersection(viewport) else {
            return;
        };

        let state = tree.state.downcast_ref::<ViewportState>();
        let (pan_offset, moving_block) = match &state.drag {
            LocalDrag::Pan { offset, .. } => (*offset, None),
            LocalDrag::MoveBlock {
                block_id, offset, ..
            } => {
                let effective_offset = if self.board.snap_to_grid {
                    if let Some(block) = self.board.blocks.iter().find(|b| b.id == *block_id) {
                        let zoom = self.board.zoom;
                        let snapped_x = snap_to_grid(block.x + offset.x / zoom);
                        let snapped_y = snap_to_grid(block.y + offset.y / zoom);
                        Vector::new((snapped_x - block.x) * zoom, (snapped_y - block.y) * zoom)
                    } else {
                        *offset
                    }
                } else {
                    *offset
                };
                (Vector::ZERO, Some((block_id.as_str(), effective_offset)))
            }
            _ => (Vector::ZERO, None),
        };
        let is_dragging = !matches!(state.drag, LocalDrag::None) || self.active_drag.is_some();

        renderer.with_layer(clipped_viewport, |renderer| {
            // 0. World-space grid background
            let mut grid_frame = canvas::Frame::new(renderer, bounds.size());
            draw_canvas_grid(
                &mut grid_frame,
                bounds.size(),
                self.board.pan_x + pan_offset.x,
                self.board.pan_y + pan_offset.y,
                self.board.zoom,
                Palette::from_theme(theme),
            );
            let grid_geom = grid_frame.into_geometry();
            renderer.with_translation(Vector::new(bounds.x, bounds.y), |renderer| {
                renderer.draw_geometry(grid_geom);
            });

            // 1. Empty board hint
            if self.blocks.is_empty() {
                if let (Some(child), Some(child_tree), Some(child_layout)) = (
                    self.children.first(),
                    tree.children.first(),
                    layout.children().next(),
                ) {
                    child.as_widget().draw(
                        child_tree,
                        renderer,
                        theme,
                        style,
                        child_layout,
                        cursor,
                        &clipped_viewport,
                    );
                }
                return;
            }

            // 2. Connections (static connections cached in zoomed world-space; moving/pending drawn live)
            let moving_block_idx = moving_block
                .and_then(|(id, _)| self.board.blocks.iter().position(|b| b.id == id));
            if state.cached_revision.get() != self.connections_revision
                || state.cached_moving_block.get() != moving_block_idx
            {
                state.connections_cache.clear();
                state.cached_revision.set(self.connections_revision);
                state.cached_moving_block.set(moving_block_idx);
            }

            let is_dark = theme.extended_palette().is_dark;
            let moving_id_opt = moving_block.map(|(id, _)| id);
            if let Some(static_bounds) = static_connections_bounds(self.board, moving_id_opt) {
                let static_geom =
                    state
                        .connections_cache
                        .draw_with_bounds(renderer, static_bounds, |frame| {
                            draw_static_connections(
                                frame,
                                self.board,
                                self.selected_connection_id,
                                moving_id_opt,
                                is_dark,
                            );
                        });
                renderer.with_translation(
                    Vector::new(
                        bounds.x + self.board.pan_x + pan_offset.x,
                        bounds.y + self.board.pan_y + pan_offset.y,
                    ),
                    |renderer| {
                        renderer.draw_geometry(static_geom);
                    },
                );
            }

            if let Some((moving_id, move_offset)) = moving_block {
                let has_moving_conns = self
                    .board
                    .connections
                    .iter()
                    .any(|c| c.from_block_id == moving_id || c.to_block_id == moving_id);
                if has_moving_conns {
                    let mut frame = canvas::Frame::new(renderer, bounds.size());
                    draw_moving_connections(
                        &mut frame,
                        self.board,
                        self.selected_connection_id,
                        moving_id,
                        move_offset,
                        is_dark,
                    );
                    let geom = frame.into_geometry();
                    renderer.with_translation(
                        Vector::new(bounds.x, bounds.y),
                        |renderer| {
                            renderer.draw_geometry(geom);
                        },
                    );
                }
            }

            if let Some((from_id, from_side)) = self.pending_connection {
                if let Some(cursor_pos) = cursor.position_in(bounds) {
                    let mut frame = canvas::Frame::new(renderer, bounds.size());
                    draw_pending_connection(
                        &mut frame,
                        self.board,
                        from_id,
                        from_side,
                        cursor_pos,
                    );
                    let geom = frame.into_geometry();
                    renderer.with_translation(
                        Vector::new(bounds.x, bounds.y),
                        |renderer| {
                            renderer.draw_geometry(geom);
                        },
                    );
                }
            }

            // 3. Visible blocks in back-to-front order with viewport culling and GPU translation
            let child_cursor = if is_dragging {
                mouse::Cursor::Unavailable
            } else {
                cursor
            };

            for ((child, child_tree), (child_layout, meta)) in self
                .children
                .iter()
                .zip(tree.children.iter())
                .zip(layout.children().zip(self.blocks.iter()))
            {
                let mut tx = pan_offset;
                if let Some((moving_id, move_offset)) = moving_block {
                    if meta.id == moving_id {
                        tx = tx + move_offset;
                    }
                }

                let shifted_bounds = child_layout.bounds() + tx;
                let Some(visible_bounds) = shifted_bounds.intersection(&clipped_viewport) else {
                    continue;
                };

                let child_viewport = Rectangle {
                    x: visible_bounds.x - tx.x,
                    y: visible_bounds.y - tx.y,
                    width: visible_bounds.width,
                    height: visible_bounds.height,
                };

                renderer.with_layer(visible_bounds, |renderer| {
                    renderer.with_translation(tx, |renderer| {
                        child.as_widget().draw(
                            child_tree,
                            renderer,
                            theme,
                            style,
                            child_layout,
                            child_cursor,
                            &child_viewport,
                        );
                    });
                });
            }
        });
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let overlays: Vec<_> = self
            .children
            .iter_mut()
            .zip(tree.children.iter_mut())
            .zip(layout.children())
            .filter_map(|((child, child_tree), child_layout)| {
                child.as_widget_mut().overlay(
                    child_tree,
                    child_layout,
                    renderer,
                    viewport,
                    translation,
                )
            })
            .collect();

        if overlays.is_empty() {
            None
        } else {
            Some(overlay::Group::with_children(overlays).overlay())
        }
    }
}

fn draw_canvas_grid(
    frame: &mut canvas::Frame,
    bounds_size: Size,
    pan_x: f32,
    pan_y: f32,
    zoom: f32,
    palette: Palette,
) {
    let step = (GRID_SIZE * zoom).max(4.0);

    let ix_start = (-pan_x / step).floor() as i32;
    let ix_end = ((bounds_size.width - pan_x) / step).ceil() as i32;
    let iy_start = (-pan_y / step).floor() as i32;
    let iy_end = ((bounds_size.height - pan_y) / step).ceil() as i32;

    let mut minor_builder = canvas::path::Builder::new();
    let mut major_builder = canvas::path::Builder::new();

    for ix in ix_start..=ix_end {
        let x = (pan_x + ix as f32 * step).round() + 0.5;
        let builder = if ix.rem_euclid(GRID_MAJOR_EVERY) == 0 {
            &mut major_builder
        } else {
            &mut minor_builder
        };
        builder.move_to(Point::new(x, 0.0));
        builder.line_to(Point::new(x, bounds_size.height));
    }

    for iy in iy_start..=iy_end {
        let y = (pan_y + iy as f32 * step).round() + 0.5;
        let builder = if iy.rem_euclid(GRID_MAJOR_EVERY) == 0 {
            &mut major_builder
        } else {
            &mut minor_builder
        };
        builder.move_to(Point::new(0.0, y));
        builder.line_to(Point::new(bounds_size.width, y));
    }

    let minor_path = minor_builder.build();
    let major_path = major_builder.build();

    frame.stroke(
        &minor_path,
        canvas::Stroke::default()
            .with_color(palette.grid_line)
            .with_width(1.0),
    );
    frame.stroke(
        &major_path,
        canvas::Stroke::default()
            .with_color(palette.grid_line_major)
            .with_width(1.0),
    );
}

fn static_connections_bounds(board: &Board, exclude_block_id: Option<&str>) -> Option<Rectangle> {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut any = false;

    for conn in &board.connections {
        if let Some(excluded) = exclude_block_id {
            if conn.from_block_id == excluded || conn.to_block_id == excluded {
                continue;
            }
        }
        let Some((p0, c1, c2, p3)) = connection_curve_world_zoomed(board, conn) else {
            continue;
        };
        any = true;
        for pt in [p0, c1, c2, p3] {
            min_x = min_x.min(pt.x);
            min_y = min_y.min(pt.y);
            max_x = max_x.max(pt.x);
            max_y = max_y.max(pt.y);
        }
    }

    if !any {
        return None;
    }

    let pad = (32.0 * board.zoom).max(24.0);
    Some(Rectangle {
        x: min_x - pad,
        y: min_y - pad,
        width: (max_x - min_x + pad * 2.0).max(1.0),
        height: (max_y - min_y + pad * 2.0).max(1.0),
    })
}

fn draw_static_connections(
    frame: &mut canvas::Frame,
    board: &Board,
    selected_connection_id: Option<&str>,
    exclude_block_id: Option<&str>,
    is_dark: bool,
) {
    let zoom = board.zoom;
    for conn in &board.connections {
        if let Some(excluded) = exclude_block_id {
            if conn.from_block_id == excluded || conn.to_block_id == excluded {
                continue;
            }
        }
        let Some((p0, c1, c2, p3)) = connection_curve_world_zoomed(board, conn) else {
            continue;
        };
        let is_selected = selected_connection_id == Some(conn.id.as_str());
        stroke_connection(frame, conn, p0, c1, c2, p3, zoom, is_selected, is_dark);
    }
}

fn draw_moving_connections(
    frame: &mut canvas::Frame,
    board: &Board,
    selected_connection_id: Option<&str>,
    moving_block_id: &str,
    move_offset: Vector,
    is_dark: bool,
) {
    let zoom = board.zoom;
    for conn in &board.connections {
        if conn.from_block_id != moving_block_id && conn.to_block_id != moving_block_id {
            continue;
        }
        let Some((p0, c1, c2, p3)) =
            connection_curve_with_offset(board, conn, Some((moving_block_id, move_offset)))
        else {
            continue;
        };
        let is_selected = selected_connection_id == Some(conn.id.as_str());
        stroke_connection(frame, conn, p0, c1, c2, p3, zoom, is_selected, is_dark);
    }
}

fn draw_pending_connection(
    frame: &mut canvas::Frame,
    board: &Board,
    from_id: &str,
    from_side: BlockSide,
    cursor_pos: Point,
) {
    let zoom = board.zoom;
    let Some(from_block) = board.blocks.iter().find(|b| b.id == from_id) else {
        return;
    };

    let (ax, ay) = from_block.anchor_point(from_side);
    let p0 = Point::new(ax * zoom + board.pan_x, ay * zoom + board.pan_y);
    let p3 = cursor_pos;
    let (nx, ny) = from_side.normal();
    let dist = ((p3.x - p0.x).powi(2) + (p3.y - p0.y).powi(2))
        .sqrt()
        .max(20.0);
    let handle = (dist * 0.35).min(220.0 * zoom);
    let c1 = Point::new(p0.x + nx * handle, p0.y + ny * handle);
    let c2 = Point::new(
        p3.x - (p3.x - c1.x) * 0.25,
        p3.y - (p3.y - c1.y) * 0.25,
    );

    let preview_path = canvas::Path::new(|builder| {
        builder.move_to(p0);
        builder.bezier_curve_to(c1, c2, p3);
    });
    let preview_color = Color::from_rgba(0.55, 0.78, 1.0, 0.85);
    let preview_dash = [8.0, 6.0];
    frame.stroke(
        &preview_path,
        canvas::Stroke {
            style: canvas::Style::Solid(preview_color),
            width: (2.2 * zoom).clamp(1.5, 4.0),
            line_cap: canvas::LineCap::Round,
            line_join: canvas::LineJoin::Round,
            line_dash: canvas::LineDash {
                segments: &preview_dash,
                offset: 0,
            },
        },
    );
    draw_arrowhead(frame, p0, c2, p3, zoom, preview_color);
}

fn stroke_connection(
    frame: &mut canvas::Frame,
    conn: &Connection,
    p0: Point,
    c1: Point,
    c2: Point,
    p3: Point,
    zoom: f32,
    is_selected: bool,
    is_dark: bool,
) {
    let is_default_gray = (conn.color[0] - 0.72).abs() < 0.02
        && (conn.color[1] - 0.72).abs() < 0.02
        && (conn.color[2] - 0.72).abs() < 0.02;
    let (r, g, b) = if !is_dark && is_default_gray {
        (0.36, 0.39, 0.44)
    } else {
        (conn.color[0], conn.color[1], conn.color[2])
    };
    let color = Color::from_rgb(r, g, b);
    let stroke_width = (2.4 * zoom).clamp(1.5, 5.0);

    let path = canvas::Path::new(|builder| {
        builder.move_to(p0);
        builder.bezier_curve_to(c1, c2, p3);
    });

    if is_selected {
        let glow_color = Color::from_rgba(r, g, b, 0.28);
        frame.stroke(
            &path,
            canvas::Stroke {
                style: canvas::Style::Solid(glow_color),
                width: stroke_width + 6.0,
                line_cap: canvas::LineCap::Round,
                line_join: canvas::LineJoin::Round,
                line_dash: canvas::LineDash::default(),
            },
        );
    }

    let dotted_segments = [(1.5 * zoom).max(1.0), (7.5 * zoom).max(4.0)];
    let dashed_segments = [(12.0 * zoom).max(6.0), (9.0 * zoom).max(5.0)];
    let line_dash = match conn.style {
        ConnectionStyle::Solid => canvas::LineDash::default(),
        ConnectionStyle::Dotted => canvas::LineDash {
            segments: &dotted_segments,
            offset: 0,
        },
        ConnectionStyle::Dashed => canvas::LineDash {
            segments: &dashed_segments,
            offset: 0,
        },
    };

    frame.stroke(
        &path,
        canvas::Stroke {
            style: canvas::Style::Solid(color),
            width: stroke_width,
            line_cap: canvas::LineCap::Round,
            line_join: canvas::LineJoin::Round,
            line_dash,
        },
    );

    // Start anchor dot
    let dot_radius = (3.5 * zoom).clamp(2.0, 6.0);
    frame.fill(&canvas::Path::circle(p0, dot_radius), color);

    // Optional arrowhead
    if conn.has_arrow {
        draw_arrowhead(frame, p0, c2, p3, zoom, color);
    }
}

fn connection_curve_world_zoomed(
    board: &Board,
    conn: &Connection,
) -> Option<(Point, Point, Point, Point)> {
    let from_block = board.blocks.iter().find(|b| b.id == conn.from_block_id)?;
    let to_block = board.blocks.iter().find(|b| b.id == conn.to_block_id)?;

    let (x0, y0) = from_block.anchor_point(conn.from_side);
    let (x3, y3) = to_block.anchor_point(conn.to_side);
    let zoom = board.zoom;

    let p0 = Point::new(x0 * zoom, y0 * zoom);
    let p3 = Point::new(x3 * zoom, y3 * zoom);
    Some(bezier_handles(p0, p3, conn, zoom))
}

fn connection_curve_with_offset(
    board: &Board,
    conn: &Connection,
    moving_block: Option<(&str, Vector)>,
) -> Option<(Point, Point, Point, Point)> {
    let from_block = board.blocks.iter().find(|b| b.id == conn.from_block_id)?;
    let to_block = board.blocks.iter().find(|b| b.id == conn.to_block_id)?;

    let (x0, y0) = from_block.anchor_point(conn.from_side);
    let (x3, y3) = to_block.anchor_point(conn.to_side);
    let zoom = board.zoom;

    let mut p0 = Point::new(x0 * zoom + board.pan_x, y0 * zoom + board.pan_y);
    let mut p3 = Point::new(x3 * zoom + board.pan_x, y3 * zoom + board.pan_y);

    if let Some((moving_id, offset)) = moving_block {
        if conn.from_block_id == moving_id {
            p0 = p0 + offset;
        }
        if conn.to_block_id == moving_id {
            p3 = p3 + offset;
        }
    }

    Some(bezier_handles(p0, p3, conn, zoom))
}

fn connection_curve(board: &Board, conn: &Connection) -> Option<(Point, Point, Point, Point)> {
    connection_curve_with_offset(board, conn, None)
}

fn bezier_handles(
    p0: Point,
    p3: Point,
    conn: &Connection,
    zoom: f32,
) -> (Point, Point, Point, Point) {
    let (n0x, n0y) = conn.from_side.normal();
    let (n3x, n3y) = conn.to_side.normal();

    let dist = ((p3.x - p0.x).powi(2) + (p3.y - p0.y).powi(2))
        .sqrt()
        .max(20.0);
    let handle_len = (dist * 0.45 * conn.curvature).clamp(-420.0 * zoom, 420.0 * zoom);

    let c1 = Point::new(p0.x + n0x * handle_len, p0.y + n0y * handle_len);
    let c2 = Point::new(p3.x + n3x * handle_len, p3.y + n3y * handle_len);

    (p0, c1, c2, p3)
}

fn eval_cubic(p0: Point, c1: Point, c2: Point, p3: Point, t: f32) -> Point {
    let u = 1.0 - t;
    let tt = t * t;
    let uu = u * u;
    let uuu = uu * u;
    let ttt = tt * t;

    let x = uuu * p0.x + 3.0 * uu * t * c1.x + 3.0 * u * tt * c2.x + ttt * p3.x;
    let y = uuu * p0.y + 3.0 * uu * t * c1.y + 3.0 * u * tt * c2.y + ttt * p3.y;
    Point::new(x, y)
}

fn hit_test_connection(board: &Board, pos: Point) -> Option<&Connection> {
    const SAMPLES: usize = 28;
    const THRESHOLD_SQ: f32 = 10.0 * 10.0;

    for conn in board.connections.iter().rev() {
        let Some((p0, c1, c2, p3)) = connection_curve(board, conn) else {
            continue;
        };

        for i in 0..=SAMPLES {
            let t = i as f32 / SAMPLES as f32;
            let pt = eval_cubic(p0, c1, c2, p3, t);
            let dx = pos.x - pt.x;
            let dy = pos.y - pt.y;
            if dx * dx + dy * dy <= THRESHOLD_SQ {
                return Some(conn);
            }
        }
    }

    None
}

fn draw_arrowhead(
    frame: &mut canvas::Frame,
    p0: Point,
    c2: Point,
    p3: Point,
    zoom: f32,
    color: Color,
) {
    let mut tx = p3.x - c2.x;
    let mut ty = p3.y - c2.y;
    let mut len = (tx * tx + ty * ty).sqrt();

    if len < 1.0 {
        tx = p3.x - p0.x;
        ty = p3.y - p0.y;
        len = (tx * tx + ty * ty).sqrt();
    }

    if len < 0.001 {
        return;
    }

    tx /= len;
    ty /= len;

    let arrow_len = (12.0 * zoom).clamp(7.0, 22.0);
    let half_w = arrow_len * 0.52;
    let base_x = p3.x - tx * arrow_len;
    let base_y = p3.y - ty * arrow_len;
    let px = -ty;
    let py = tx;

    let left = Point::new(base_x + px * half_w, base_y + py * half_w);
    let right = Point::new(base_x - px * half_w, base_y - py * half_w);

    let head = canvas::Path::new(|builder| {
        builder.move_to(p3);
        builder.line_to(left);
        builder.line_to(right);
        builder.close();
    });

    frame.fill(&head, color);
}

fn toolbar_button_style(
    theme: &Theme,
    status: button::Status,
    radii: CornerRadii,
) -> button::Style {
    let p = Palette::from_theme(theme);
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => p.button_primary_hover,
        _ => p.button_primary,
    };

    button::Style {
        background: Some(Background::Color(background)),
        text_color: p.text_primary,
        border: Border {
            color: p.button_primary_border,
            width: 1.0,
            radius: radii.sm.into(),
        },
        ..button::Style::default()
    }
}

fn active_pill_button_style(
    theme: &Theme,
    status: button::Status,
    radii: CornerRadii,
) -> button::Style {
    let p = Palette::from_theme(theme);
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => p.pill_active_hover,
        _ => p.pill_active_bg,
    };

    button::Style {
        background: Some(Background::Color(background)),
        text_color: p.text_primary,
        border: Border {
            color: p.pill_active_border,
            width: 1.0,
            radius: radii.sm.into(),
        },
        ..button::Style::default()
    }
}

fn secondary_toolbar_button_style(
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
        text_color: p.text_secondary,
        border: Border {
            color: p.button_secondary_border,
            width: 1.0,
            radius: radii.sm.into(),
        },
        ..button::Style::default()
    }
}

fn danger_toolbar_button_style(
    theme: &Theme,
    status: button::Status,
    radii: CornerRadii,
) -> button::Style {
    let p = Palette::from_theme(theme);
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => p.danger_hover,
        _ => p.danger_bg,
    };

    button::Style {
        background: Some(Background::Color(background)),
        text_color: p.danger_text,
        border: Border {
            color: p.danger_border,
            width: 1.0,
            radius: radii.sm.into(),
        },
        ..button::Style::default()
    }
}

fn danger_icon_button_style(
    theme: &Theme,
    status: button::Status,
    radii: CornerRadii,
) -> button::Style {
    let p = Palette::from_theme(theme);
    let (background, text_color) = match status {
        button::Status::Hovered | button::Status::Pressed => {
            (Some(Background::Color(p.danger_hover)), p.danger_text)
        }
        _ => (None, p.text_muted),
    };

    button::Style {
        background,
        text_color,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: radii.xs.into(),
        },
        ..button::Style::default()
    }
}

fn subtle_icon_button_style(
    theme: &Theme,
    status: button::Status,
    radii: CornerRadii,
) -> button::Style {
    let p = Palette::from_theme(theme);
    let (background, text_color) = match status {
        button::Status::Hovered | button::Status::Pressed => {
            (Some(Background::Color(p.nav_hover_bg)), p.text_primary)
        }
        _ => (None, p.text_muted),
    };

    button::Style {
        background,
        text_color,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: radii.xs.into(),
        },
        ..button::Style::default()
    }
}

fn table_header_input_style(
    theme: &Theme,
    status: text_input::Status,
    radii: CornerRadii,
) -> text_input::Style {
    let p = Palette::from_theme(theme);
    let border_color = match status {
        text_input::Status::Focused { .. } => p.border_focus,
        text_input::Status::Hovered => p.border_strong,
        text_input::Status::Active | text_input::Status::Disabled => p.border,
    };

    text_input::Style {
        background: Background::Color(p.table_header_bg),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: radii.xs.into(),
        },
        icon: p.text_muted,
        placeholder: p.text_subtle,
        value: p.text_primary,
        selection: p.selection,
    }
}

fn block_input_style(
    theme: &Theme,
    status: text_input::Status,
    radii: CornerRadii,
) -> text_input::Style {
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
            radius: radii.xs.into(),
        },
        icon: p.text_muted,
        placeholder: p.text_subtle,
        value: p.text_primary,
        selection: p.selection,
    }
}

fn block_editor_style(
    theme: &Theme,
    status: text_editor::Status,
    radii: CornerRadii,
) -> text_editor::Style {
    let p = Palette::from_theme(theme);
    let border_color = match status {
        text_editor::Status::Focused { .. } => p.border_focus,
        text_editor::Status::Hovered => p.border_strong,
        text_editor::Status::Active | text_editor::Status::Disabled => p.border,
    };

    text_editor::Style {
        background: Background::Color(p.input_bg),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: radii.xs.into(),
        },
        placeholder: p.text_subtle,
        value: p.text_primary,
        selection: p.selection,
    }
}
