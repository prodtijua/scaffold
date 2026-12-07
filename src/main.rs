use std::collections::HashMap;
use std::time::{Duration, Instant};

use iced::alignment::Vertical;
use iced::border;
use iced::keyboard::key::{Key, Named};
use iced::widget::{
    Id, Space, button, canvas, column, container, grid, operation, row, scrollable, slider, stack,
    text, text_editor, text_input, toggler,
};
use iced::{
    Background, Border, Color, Element, Fill, Point, Rectangle, Renderer, Subscription, Task, Theme,
    keyboard, mouse, time, window,
};
use uuid::Uuid;

mod components;
mod models;
mod storage;
mod theme;

use components::{
    COMMAND_PALETTE_INPUT_ID, CalendarView, DAY_TIMELINE_SCROLLABLE_ID, WeekStart, board_canvas,
    command_palette, current_date, current_time_minutes, current_unix_secs, daily_calendar,
    day_timeline_scroll_y, filtered_commands, header, monthly_calendar, shift_date, sidebar,
    today_widget, yearly_calendar,
};
use models::{
    BlockContent, BlockSide, Board, CanvasBlock, Connection, ConnectionStyle, TodoItem,
};
use theme::{
    AppTheme, BOLD_FONT, CornerRadii, DEFAULT_CORNER_RADIUS, MAX_CORNER_RADIUS, MIN_CORNER_RADIUS,
    Palette, SEMIBOLD_FONT,
};

const CREATE_BOARD_INPUT_ID: &str = "create_board_input";
const RENAME_BOARD_INPUT_ID: &str = "rename_board_input";
const UPLOAD_IMAGE_INPUT_ID: &str = "upload_image_input";
const MIN_ZOOM: f32 = 0.4;
const MAX_ZOOM: f32 = 2.5;
const MIN_BLOCK_WIDTH: f32 = 180.0;
const MIN_BLOCK_HEIGHT: f32 = 130.0;
const MIN_IMAGE_SIZE: f32 = 60.0;
const MAX_INITIAL_IMAGE_SIZE: f32 = 360.0;
pub(crate) const GRID_SIZE: f32 = 20.0;
const THEME_TRANSITION_DURATION_SECS: f32 = 0.42;

pub(crate) fn snap_to_grid(value: f32) -> f32 {
    (value / GRID_SIZE).round() * GRID_SIZE
}

#[derive(Debug, Clone)]
struct ThemeTransition {
    from_bg: Color,
    edge_color: Color,
    started_at: Instant,
    progress: f32,
}

#[derive(Debug, Clone)]
pub(crate) enum CanvasDrag {
    Pan {
        last_cursor: Option<Point>,
    },
    MoveBlock {
        block_id: String,
        last_cursor: Option<Point>,
    },
    ResizeBlock {
        block_id: String,
        last_cursor: Option<Point>,
    },
}

// The application state
struct Planner {
    current_page: Page,
    boards: Vec<Board>,
    selected_board_id: Option<String>,
    creating_board: bool,
    new_board_name: String,
    renaming_board_id: Option<String>,
    rename_board_name: String,
    command_palette_open: bool,
    command_query: String,
    command_palette_selected: usize,
    pending_delete_board_id: Option<String>,
    uploading_image: bool,
    upload_image_path: String,
    upload_image_error: Option<String>,
    text_editors: HashMap<String, text_editor::Content>,
    image_handles: HashMap<String, iced::widget::image::Handle>,
    canvas_drag: Option<CanvasDrag>,
    hovered_block_id: Option<String>,
    pending_connection: Option<(String, BlockSide)>,
    selected_connection_id: Option<String>,
    connections_revision: u64,
    calendar_year: i32,
    calendar_month: u32,
    calendar_view: CalendarView,
    selected_day: (i32, u32, u32),
    today: (i32, u32, u32),
    current_time_mins: u32,
    theme: AppTheme,
    corner_radius: f32,
    week_start: WeekStart,
    theme_transition: Option<ThemeTransition>,
    persist: bool,
}

impl Default for Planner {
    fn default() -> Self {
        let today = current_date();
        Self {
            current_page: Page::default(),
            boards: Vec::new(),
            selected_board_id: None,
            creating_board: false,
            new_board_name: String::new(),
            renaming_board_id: None,
            rename_board_name: String::new(),
            command_palette_open: false,
            command_query: String::new(),
            command_palette_selected: 0,
            pending_delete_board_id: None,
            uploading_image: false,
            upload_image_path: String::new(),
            upload_image_error: None,
            text_editors: HashMap::new(),
            image_handles: HashMap::new(),
            canvas_drag: None,
            hovered_block_id: None,
            pending_connection: None,
            selected_connection_id: None,
            connections_revision: 0,
            calendar_year: today.0,
            calendar_month: today.1,
            calendar_view: CalendarView::default(),
            selected_day: today,
            today,
            current_time_mins: current_time_minutes(),
            theme: AppTheme::default(),
            corner_radius: DEFAULT_CORNER_RADIUS,
            week_start: WeekStart::default(),
            theme_transition: None,
            persist: false,
        }
    }
}

impl Planner {
    fn new() -> Self {
        let boards = storage::load_boards();
        let theme = storage::load_theme();
        let corner_radius = storage::load_corner_radius();
        let week_start = storage::load_week_start();
        let mut text_editors = HashMap::new();
        let mut image_handles = HashMap::new();
        for board in &boards {
            for block in &board.blocks {
                match &block.content {
                    BlockContent::Text { body, .. } => {
                        text_editors
                            .insert(block.id.clone(), text_editor::Content::with_text(body));
                    }
                    BlockContent::Image { path, .. } => {
                        if std::path::Path::new(path).is_file() {
                            image_handles.insert(
                                block.id.clone(),
                                iced::widget::image::Handle::from_path(path),
                            );
                        }
                    }
                    BlockContent::TodoList { .. } | BlockContent::Table { .. } => {}
                }
            }
        }

        Self {
            boards,
            text_editors,
            image_handles,
            theme,
            corner_radius,
            week_start,
            persist: true,
            ..Self::default()
        }
    }

    fn active_board_mut(&mut self) -> Option<&mut Board> {
        let id = self.selected_board_id.as_deref()?;
        self.boards.iter_mut().find(|board| board.id == id)
    }

    fn save_if_persistent(&self) {
        if self.persist {
            storage::save_boards(&self.boards);
        }
    }

    pub(crate) fn radii(&self) -> CornerRadii {
        CornerRadii::from_base(self.corner_radius)
    }

    fn bump_connections_revision(&mut self) {
        self.connections_revision = self.connections_revision.wrapping_add(1);
    }

    fn close_upload_image_modal(&mut self) {
        self.uploading_image = false;
        self.upload_image_path.clear();
        self.upload_image_error = None;
    }

    fn try_add_image_block(&mut self, raw_path: &str) -> Result<(), String> {
        let trimmed = raw_path.trim().trim_matches('"').trim_matches('\'');
        if trimmed.is_empty() {
            return Err(String::from("Please choose an image file or enter a path."));
        }

        let (natural_width, natural_height) = load_image_dimensions(trimmed)?;
        let nw = natural_width.max(1) as f32;
        let nh = natural_height.max(1) as f32;
        let scale = (MAX_INITIAL_IMAGE_SIZE / nw.max(nh)).min(1.0);
        let aspect = nw / nh;
        let min_w = MIN_IMAGE_SIZE.max(MIN_IMAGE_SIZE * aspect);
        let width = (nw * scale).max(min_w);
        let height = width / aspect;

        let block_id = Uuid::new_v4().to_string();
        let added = if let Some(board) = self.active_board_mut() {
            let offset = (board.blocks.len() % 6) as f32 * 28.0;
            let raw_x = (-board.pan_x + 48.0 + offset) / board.zoom;
            let raw_y = (-board.pan_y + 48.0 + offset) / board.zoom;
            let (x, y) = if board.snap_to_grid {
                (snap_to_grid(raw_x), snap_to_grid(raw_y))
            } else {
                (raw_x, raw_y)
            };
            board.blocks.push(CanvasBlock {
                id: block_id.clone(),
                x,
                y,
                width,
                height,
                content: BlockContent::Image {
                    path: trimmed.to_string(),
                    natural_width,
                    natural_height,
                },
            });
            true
        } else {
            false
        };

        if added {
            self.image_handles.insert(
                block_id,
                iced::widget::image::Handle::from_path(trimmed),
            );
            self.close_upload_image_modal();
            self.save_if_persistent();
            Ok(())
        } else {
            Err(String::from("No active board selected."))
        }
    }
}

fn load_image_dimensions(path: &str) -> Result<(u32, u32), String> {
    let reader = image::ImageReader::open(path)
        .map_err(|err| format!("Could not open file: {}", err))?
        .with_guessed_format()
        .map_err(|err| format!("Could not read image format: {}", err))?;

    if reader.format().is_none() {
        return Err(String::from(
            "Unsupported image format. Use PNG, JPG, WebP, GIF, BMP, TIFF, ICO, or QOI.",
        ));
    }

    let (w, h) = reader
        .into_dimensions()
        .map_err(|err| format!("Invalid or unsupported image: {}", err))?;

    if w == 0 || h == 0 {
        return Err(String::from("Image has invalid zero dimensions."));
    }

    Ok((w, h))
}

fn resize_block_dimensions(block: &mut CanvasBlock, dx: f32, dy: f32, zoom: f32) -> bool {
    let (next_w, next_h) = match &block.content {
        BlockContent::Image {
            natural_width,
            natural_height,
            ..
        } => {
            let aspect = (*natural_width).max(1) as f32 / (*natural_height).max(1) as f32;
            let delta_w = dx / zoom;
            let delta_h = dy / zoom;
            let proposed_w = if delta_w.abs() >= (delta_h * aspect).abs() {
                block.width + delta_w
            } else {
                block.width + delta_h * aspect
            };
            let min_w = MIN_IMAGE_SIZE.max(MIN_IMAGE_SIZE * aspect);
            let w = proposed_w.max(min_w);
            (w, w / aspect)
        }
        _ => (
            (block.width + dx / zoom).max(MIN_BLOCK_WIDTH),
            (block.height + dy / zoom).max(MIN_BLOCK_HEIGHT),
        ),
    };

    if (next_w - block.width).abs() > f32::EPSILON || (next_h - block.height).abs() > f32::EPSILON
    {
        block.width = next_w;
        block.height = next_h;
        true
    } else {
        false
    }
}

fn snap_block_dimensions(block: &mut CanvasBlock) -> bool {
    let (next_w, next_h) = match &block.content {
        BlockContent::Image {
            natural_width,
            natural_height,
            ..
        } => {
            let aspect = (*natural_width).max(1) as f32 / (*natural_height).max(1) as f32;
            let min_w = MIN_IMAGE_SIZE.max(MIN_IMAGE_SIZE * aspect);
            let w = snap_to_grid(block.width).max(min_w);
            (w, w / aspect)
        }
        _ => (
            snap_to_grid(block.width.max(MIN_BLOCK_WIDTH)),
            snap_to_grid(block.height.max(MIN_BLOCK_HEIGHT)),
        ),
    };

    if (next_w - block.width).abs() > f32::EPSILON || (next_h - block.height).abs() > f32::EPSILON
    {
        block.width = next_w;
        block.height = next_h;
        true
    } else {
        false
    }
}

// The pages our application can display
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Page {
    #[default]
    Home,
    Boards,
    Board,
    Planner,
    Settings,
}

// Messages represent user interactions
#[derive(Debug, Clone)]
pub(crate) enum Message {
    Navigate(Page),
    OpenPlanner(CalendarView),
    OpenBoard(String),
    CreateBoard,
    NewBoardNameChanged(String),
    ConfirmCreateBoard,
    CancelCreateBoard,
    RequestRenameBoard(String),
    RenameBoardNameChanged(String),
    ConfirmRenameBoard,
    CancelRenameBoard,
    RequestDeleteBoard(String),
    ConfirmDeleteBoard,
    CancelDeleteBoard,
    OpenCommandPalette,
    CloseCommandPalette,
    CommandPaletteQueryChanged(String),
    CommandPaletteSelectNext,
    CommandPaletteSelectPrevious,
    CommandPaletteExecuteSelected,
    AddTextBlock,
    AddTodoBlock,
    AddTableBlock,
    RequestAddImageBlock,
    UploadImagePathChanged(String),
    BrowseImageFile,
    ImageFilePicked(Option<String>),
    ConfirmAddImageBlock,
    CancelAddImageBlock,
    DeleteBlock(String),
    UpdateBlockTitle(String, String),
    TextBlockAction(String, text_editor::Action),
    UpdateTodoDraft(String, String),
    AddTodoItem(String),
    ToggleTodoItem(String, String, bool),
    UpdateTodoItemText(String, String, String),
    DeleteTodoItem(String, String),
    UpdateTableHeader(String, usize, String),
    UpdateTableCell(String, usize, usize, String),
    AddTableRow(String),
    DeleteTableRow(String, usize),
    AddTableColumn(String),
    DeleteTableColumn(String, usize),
    #[allow(dead_code)]
    StartPanCanvas,
    StartDragBlock(String),
    StartResizeBlock(String),
    #[allow(dead_code)]
    CanvasPointerMoved(Point),
    CommitCanvasPan(f32, f32),
    CommitBlockMove(String, f32, f32),
    ResizeBlockBy(String, f32, f32),
    EndCanvasDrag,
    ZoomCanvas(mouse::ScrollDelta),
    ZoomIn,
    ZoomOut,
    ResetCanvasView,
    ToggleSnapToGrid,
    HoverBlock(Option<String>),
    HoverBlockExit(String),
    ClickBlockPort(String, BlockSide),
    CancelPendingConnection,
    SelectConnection(String),
    DeselectConnection,
    SetConnectionColor([f32; 3]),
    SetConnectionStyle(ConnectionStyle),
    ToggleConnectionArrow,
    SetConnectionCurvature(f32),
    DeleteSelectedConnection,
    CalendarPrevMonth,
    CalendarNextMonth,
    CalendarPrevDay,
    CalendarNextDay,
    CalendarPrevYear,
    CalendarNextYear,
    CalendarToday,
    SelectCalendarDay(i32, u32, u32),
    SelectCalendarMonth(i32, u32),
    SetCalendarView(CalendarView),
    CalendarTimeTick,
    ToggleLightTheme(bool),
    SetCornerRadius(f32),
    SetWeekStart(WeekStart),
    ThemeTransitionTick(Instant),
}

// Handle messages and update application state
fn update(state: &mut Planner, message: Message) -> Task<Message> {
    match message {
        Message::Navigate(page) => {
            state.current_page = page;
            if page != Page::Board {
                state.selected_board_id = None;
                state.canvas_drag = None;
                state.hovered_block_id = None;
                state.pending_connection = None;
                state.selected_connection_id = None;
            }
            state.creating_board = false;
            state.new_board_name.clear();
            state.command_palette_open = false;
            state.command_query.clear();
            state.command_palette_selected = 0;
            state.pending_delete_board_id = None;
            state.close_upload_image_modal();
            Task::none()
        }
        Message::OpenPlanner(view) => {
            state.current_page = Page::Planner;
            state.selected_board_id = None;
            state.canvas_drag = None;
            state.hovered_block_id = None;
            state.pending_connection = None;
            state.selected_connection_id = None;
            state.creating_board = false;
            state.new_board_name.clear();
            state.command_palette_open = false;
            state.command_query.clear();
            state.command_palette_selected = 0;
            state.pending_delete_board_id = None;
            state.close_upload_image_modal();

            let today = current_date();
            state.today = today;
            state.current_time_mins = current_time_minutes();
            state.calendar_view = view;

            if view == CalendarView::Day {
                state.selected_day = today;
                state.calendar_year = today.0;
                state.calendar_month = today.1;
                operation::scroll_to(
                    Id::new(DAY_TIMELINE_SCROLLABLE_ID),
                    operation::AbsoluteOffset {
                        x: None,
                        y: Some(day_timeline_scroll_y(state.current_time_mins)),
                    },
                )
            } else {
                Task::none()
            }
        }
        Message::OpenBoard(id) => {
            let now = current_unix_secs();
            if let Some(board) = state.boards.iter_mut().find(|b| b.id == id) {
                board.last_opened_at = now;
            }
            state.selected_board_id = Some(id);
            state.current_page = Page::Board;
            state.canvas_drag = None;
            state.hovered_block_id = None;
            state.pending_connection = None;
            state.selected_connection_id = None;
            state.creating_board = false;
            state.new_board_name.clear();
            state.command_palette_open = false;
            state.command_query.clear();
            state.command_palette_selected = 0;
            state.pending_delete_board_id = None;
            state.close_upload_image_modal();
            state.bump_connections_revision();
            state.save_if_persistent();
            Task::none()
        }
        Message::CreateBoard => {
            state.creating_board = true;
            state.new_board_name.clear();
            state.command_palette_open = false;
            state.command_query.clear();
            state.command_palette_selected = 0;
            state.pending_delete_board_id = None;
            operation::focus(Id::new(CREATE_BOARD_INPUT_ID))
        }
        Message::NewBoardNameChanged(name) => {
            state.new_board_name = name;
            Task::none()
        }
        Message::ConfirmCreateBoard => {
            if state.creating_board {
                let trimmed = state.new_board_name.trim();
                let name = if trimmed.is_empty() {
                    String::from("Untitled Board")
                } else {
                    trimmed.to_string()
                };

                let mut board = Board::new(Uuid::new_v4().to_string(), name);
                board.last_opened_at = current_unix_secs();

                state.boards.push(board);
                state.creating_board = false;
                state.new_board_name.clear();
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::CancelCreateBoard => {
            state.creating_board = false;
            state.new_board_name.clear();
            Task::none()
        }
        Message::RequestRenameBoard(id) => {
            if let Some(board) = state.boards.iter().find(|b| b.id == id) {
                state.rename_board_name = board.name.clone();
                state.renaming_board_id = Some(id);
                state.creating_board = false;
                state.new_board_name.clear();
                state.command_palette_open = false;
                state.command_query.clear();
                state.command_palette_selected = 0;
                state.pending_delete_board_id = None;
                return operation::focus(Id::new(RENAME_BOARD_INPUT_ID));
            }
            Task::none()
        }
        Message::RenameBoardNameChanged(name) => {
            state.rename_board_name = name;
            Task::none()
        }
        Message::ConfirmRenameBoard => {
            if let Some(id) = state.renaming_board_id.take() {
                let trimmed = state.rename_board_name.trim();
                if !trimmed.is_empty() {
                    if let Some(board) = state.boards.iter_mut().find(|b| b.id == id) {
                        board.name = trimmed.to_string();
                        state.save_if_persistent();
                    }
                }
                state.rename_board_name.clear();
            }
            Task::none()
        }
        Message::CancelRenameBoard => {
            state.renaming_board_id = None;
            state.rename_board_name.clear();
            Task::none()
        }
        Message::RequestDeleteBoard(id) => {
            state.pending_delete_board_id = Some(id);
            state.creating_board = false;
            state.new_board_name.clear();
            state.renaming_board_id = None;
            state.rename_board_name.clear();
            state.command_palette_open = false;
            state.command_query.clear();
            state.command_palette_selected = 0;
            Task::none()
        }
        Message::ConfirmDeleteBoard => {
            if let Some(id) = state.pending_delete_board_id.take() {
                if let Some(board) = state.boards.iter().find(|board| board.id == id) {
                    for block in &board.blocks {
                        state.text_editors.remove(&block.id);
                        state.image_handles.remove(&block.id);
                    }
                }
                state.boards.retain(|board| board.id != id);
                if state.selected_board_id.as_deref() == Some(id.as_str()) {
                    state.selected_board_id = None;
                    state.canvas_drag = None;
                    if state.current_page == Page::Board {
                        state.current_page = Page::Boards;
                    }
                }
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::CancelDeleteBoard => {
            state.pending_delete_board_id = None;
            Task::none()
        }
        Message::OpenCommandPalette => {
            state.command_palette_open = true;
            state.command_palette_selected = 0;
            state.creating_board = false;
            state.new_board_name.clear();
            state.renaming_board_id = None;
            state.rename_board_name.clear();
            state.pending_delete_board_id = None;
            operation::focus(Id::new(COMMAND_PALETTE_INPUT_ID))
        }
        Message::CloseCommandPalette => {
            state.command_palette_open = false;
            state.command_query.clear();
            state.command_palette_selected = 0;
            Task::none()
        }
        Message::CommandPaletteQueryChanged(query) => {
            state.command_query = query;
            state.command_palette_selected = 0;
            Task::none()
        }
        Message::CommandPaletteSelectNext => {
            let count = filtered_commands(&state.command_query, &state.boards).len();
            if count > 0 {
                state.command_palette_selected = (state.command_palette_selected + 1) % count;
            }
            Task::none()
        }
        Message::CommandPaletteSelectPrevious => {
            let count = filtered_commands(&state.command_query, &state.boards).len();
            if count > 0 {
                state.command_palette_selected = if state.command_palette_selected == 0 {
                    count - 1
                } else {
                    state.command_palette_selected - 1
                };
            }
            Task::none()
        }
        Message::CommandPaletteExecuteSelected => {
            let commands = filtered_commands(&state.command_query, &state.boards);
            if let Some(command) = commands.get(state.command_palette_selected) {
                return update(state, command.action.clone());
            }
            Task::none()
        }
        Message::AddTextBlock => {
            let block_id = Uuid::new_v4().to_string();
            let added = if let Some(board) = state.active_board_mut() {
                let offset = (board.blocks.len() % 6) as f32 * 28.0;
                let raw_x = (-board.pan_x + 48.0 + offset) / board.zoom;
                let raw_y = (-board.pan_y + 48.0 + offset) / board.zoom;
                let (x, y) = if board.snap_to_grid {
                    (snap_to_grid(raw_x), snap_to_grid(raw_y))
                } else {
                    (raw_x, raw_y)
                };
                board.blocks.push(CanvasBlock {
                    id: block_id.clone(),
                    x,
                    y,
                    width: 280.0,
                    height: 210.0,
                    content: BlockContent::Text {
                        title: String::from("Note"),
                        body: String::new(),
                    },
                });
                true
            } else {
                false
            };

            if added {
                state
                    .text_editors
                    .insert(block_id, text_editor::Content::new());
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::AddTodoBlock => {
            let block_id = Uuid::new_v4().to_string();
            let added = if let Some(board) = state.active_board_mut() {
                let offset = (board.blocks.len() % 6) as f32 * 28.0;
                let raw_x = (-board.pan_x + 48.0 + offset) / board.zoom;
                let raw_y = (-board.pan_y + 48.0 + offset) / board.zoom;
                let (x, y) = if board.snap_to_grid {
                    (snap_to_grid(raw_x), snap_to_grid(raw_y))
                } else {
                    (raw_x, raw_y)
                };
                board.blocks.push(CanvasBlock {
                    id: block_id,
                    x,
                    y,
                    width: 280.0,
                    height: 240.0,
                    content: BlockContent::TodoList {
                        title: String::from("To-Do"),
                        items: Vec::new(),
                        draft: String::new(),
                    },
                });
                true
            } else {
                false
            };

            if added {
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::AddTableBlock => {
            let block_id = Uuid::new_v4().to_string();
            let added = if let Some(board) = state.active_board_mut() {
                let offset = (board.blocks.len() % 6) as f32 * 28.0;
                let raw_x = (-board.pan_x + 48.0 + offset) / board.zoom;
                let raw_y = (-board.pan_y + 48.0 + offset) / board.zoom;
                let (x, y) = if board.snap_to_grid {
                    (snap_to_grid(raw_x), snap_to_grid(raw_y))
                } else {
                    (raw_x, raw_y)
                };
                board.blocks.push(CanvasBlock {
                    id: block_id,
                    x,
                    y,
                    width: 420.0,
                    height: 240.0,
                    content: BlockContent::Table {
                        title: String::from("Table"),
                        headers: vec![
                            String::from("Column 1"),
                            String::from("Column 2"),
                            String::from("Column 3"),
                        ],
                        rows: vec![vec![String::new(); 3], vec![String::new(); 3]],
                    },
                });
                true
            } else {
                false
            };

            if added {
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::RequestAddImageBlock => {
            state.uploading_image = true;
            state.upload_image_path.clear();
            state.upload_image_error = None;
            state.creating_board = false;
            state.renaming_board_id = None;
            state.command_palette_open = false;
            state.pending_delete_board_id = None;
            operation::focus(Id::new(UPLOAD_IMAGE_INPUT_ID))
        }
        Message::UploadImagePathChanged(path) => {
            state.upload_image_path = path;
            state.upload_image_error = None;
            Task::none()
        }
        Message::BrowseImageFile => Task::perform(
            async {
                rfd::AsyncFileDialog::new()
                    .set_title("Upload Image")
                    .add_filter(
                        "Images",
                        &[
                            "png", "jpg", "jpeg", "webp", "gif", "bmp", "tiff", "tif", "ico",
                            "qoi",
                        ],
                    )
                    .pick_file()
                    .await
                    .map(|handle| handle.path().to_string_lossy().into_owned())
            },
            Message::ImageFilePicked,
        ),
        Message::ImageFilePicked(maybe_path) => {
            if let Some(path) = maybe_path {
                state.upload_image_path = path.clone();
                if let Err(err) = state.try_add_image_block(&path) {
                    state.upload_image_error = Some(err);
                }
            }
            Task::none()
        }
        Message::ConfirmAddImageBlock => {
            let path = state.upload_image_path.clone();
            if let Err(err) = state.try_add_image_block(&path) {
                state.upload_image_error = Some(err);
            }
            Task::none()
        }
        Message::CancelAddImageBlock => {
            state.close_upload_image_modal();
            Task::none()
        }
        Message::DeleteBlock(block_id) => {
            let mut removed_selected_conn = false;
            let selected_conn = state.selected_connection_id.clone();
            let removed = if let Some(board) = state.active_board_mut() {
                let before = board.blocks.len();
                board.blocks.retain(|block| block.id != block_id);
                board.connections.retain(|conn| {
                    let keep = conn.from_block_id != block_id && conn.to_block_id != block_id;
                    if !keep && selected_conn.as_deref() == Some(conn.id.as_str()) {
                        removed_selected_conn = true;
                    }
                    keep
                });
                board.blocks.len() != before
            } else {
                false
            };

            if removed {
                state.text_editors.remove(&block_id);
                state.image_handles.remove(&block_id);
                if state.hovered_block_id.as_deref() == Some(block_id.as_str()) {
                    state.hovered_block_id = None;
                }
                if matches!(
                    &state.pending_connection,
                    Some((id, _)) if id == &block_id
                ) {
                    state.pending_connection = None;
                }
                if removed_selected_conn {
                    state.selected_connection_id = None;
                }
                if matches!(
                    &state.canvas_drag,
                    Some(CanvasDrag::MoveBlock { block_id: id, .. } | CanvasDrag::ResizeBlock { block_id: id, .. })
                        if id == &block_id
                ) {
                    state.canvas_drag = None;
                }
                state.bump_connections_revision();
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::UpdateBlockTitle(block_id, new_title) => {
            let updated = if let Some(board) = state.active_board_mut() {
                if let Some(block) = board.blocks.iter_mut().find(|b| b.id == block_id) {
                    match &mut block.content {
                        BlockContent::Text { title, .. }
                        | BlockContent::TodoList { title, .. }
                        | BlockContent::Table { title, .. } => {
                            *title = new_title;
                            true
                        }
                        BlockContent::Image { .. } => false,
                    }
                } else {
                    false
                }
            } else {
                false
            };

            if updated {
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::TextBlockAction(block_id, action) => {
            let mut new_text = None;
            if let Some(content) = state.text_editors.get_mut(&block_id) {
                content.perform(action);
                new_text = Some(content.text());
            }

            if let Some(text_value) = new_text {
                let mut changed = false;
                if let Some(board) = state.active_board_mut() {
                    if let Some(block) = board.blocks.iter_mut().find(|b| b.id == block_id) {
                        if let BlockContent::Text { body, .. } = &mut block.content {
                            if *body != text_value {
                                *body = text_value;
                                changed = true;
                            }
                        }
                    }
                }
                if changed {
                    state.save_if_persistent();
                }
            }
            Task::none()
        }
        Message::UpdateTodoDraft(block_id, value) => {
            if let Some(board) = state.active_board_mut() {
                if let Some(block) = board.blocks.iter_mut().find(|b| b.id == block_id) {
                    if let BlockContent::TodoList { draft, .. } = &mut block.content {
                        *draft = value;
                    }
                }
            }
            Task::none()
        }
        Message::AddTodoItem(block_id) => {
            let added = if let Some(board) = state.active_board_mut() {
                if let Some(block) = board.blocks.iter_mut().find(|b| b.id == block_id) {
                    if let BlockContent::TodoList { items, draft, .. } = &mut block.content {
                        let trimmed = draft.trim();
                        if !trimmed.is_empty() {
                            items.push(TodoItem {
                                id: Uuid::new_v4().to_string(),
                                text: trimmed.to_string(),
                                done: false,
                            });
                            draft.clear();
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            };

            if added {
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::ToggleTodoItem(block_id, item_id, done) => {
            let updated = if let Some(board) = state.active_board_mut() {
                if let Some(block) = board.blocks.iter_mut().find(|b| b.id == block_id) {
                    if let BlockContent::TodoList { items, .. } = &mut block.content {
                        if let Some(item) = items.iter_mut().find(|i| i.id == item_id) {
                            item.done = done;
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            };

            if updated {
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::UpdateTodoItemText(block_id, item_id, new_text) => {
            let updated = if let Some(board) = state.active_board_mut() {
                if let Some(block) = board.blocks.iter_mut().find(|b| b.id == block_id) {
                    if let BlockContent::TodoList { items, .. } = &mut block.content {
                        if let Some(item) = items.iter_mut().find(|i| i.id == item_id) {
                            item.text = new_text;
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            };

            if updated {
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::DeleteTodoItem(block_id, item_id) => {
            let removed = if let Some(board) = state.active_board_mut() {
                if let Some(block) = board.blocks.iter_mut().find(|b| b.id == block_id) {
                    if let BlockContent::TodoList { items, .. } = &mut block.content {
                        let before = items.len();
                        items.retain(|i| i.id != item_id);
                        items.len() != before
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            };

            if removed {
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::UpdateTableHeader(block_id, col_idx, value) => {
            let updated = if let Some(board) = state.active_board_mut() {
                if let Some(block) = board.blocks.iter_mut().find(|b| b.id == block_id) {
                    if let BlockContent::Table { headers, .. } = &mut block.content {
                        if let Some(header) = headers.get_mut(col_idx) {
                            *header = value;
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            };

            if updated {
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::UpdateTableCell(block_id, row_idx, col_idx, value) => {
            let updated = if let Some(board) = state.active_board_mut() {
                if let Some(block) = board.blocks.iter_mut().find(|b| b.id == block_id) {
                    if let BlockContent::Table { rows, .. } = &mut block.content {
                        if let Some(cell) = rows.get_mut(row_idx).and_then(|r| r.get_mut(col_idx)) {
                            *cell = value;
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            };

            if updated {
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::AddTableRow(block_id) => {
            let added = if let Some(board) = state.active_board_mut() {
                if let Some(block) = board.blocks.iter_mut().find(|b| b.id == block_id) {
                    if let BlockContent::Table { headers, rows, .. } = &mut block.content {
                        rows.push(vec![String::new(); headers.len().max(1)]);
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            };

            if added {
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::DeleteTableRow(block_id, row_idx) => {
            let removed = if let Some(board) = state.active_board_mut() {
                if let Some(block) = board.blocks.iter_mut().find(|b| b.id == block_id) {
                    if let BlockContent::Table { rows, .. } = &mut block.content {
                        if rows.len() > 1 && row_idx < rows.len() {
                            rows.remove(row_idx);
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            };

            if removed {
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::AddTableColumn(block_id) => {
            let added = if let Some(board) = state.active_board_mut() {
                if let Some(block) = board.blocks.iter_mut().find(|b| b.id == block_id) {
                    if let BlockContent::Table { headers, rows, .. } = &mut block.content {
                        headers.push(format!("Column {}", headers.len() + 1));
                        for row_vals in rows.iter_mut() {
                            row_vals.push(String::new());
                        }
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            };

            if added {
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::DeleteTableColumn(block_id, col_idx) => {
            let removed = if let Some(board) = state.active_board_mut() {
                if let Some(block) = board.blocks.iter_mut().find(|b| b.id == block_id) {
                    if let BlockContent::Table { headers, rows, .. } = &mut block.content {
                        if headers.len() > 1 && col_idx < headers.len() {
                            headers.remove(col_idx);
                            for row_vals in rows.iter_mut() {
                                if col_idx < row_vals.len() {
                                    row_vals.remove(col_idx);
                                }
                            }
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            };

            if removed {
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::StartPanCanvas => {
            if state.selected_connection_id.take().is_some() {
                state.bump_connections_revision();
            }
            state.hovered_block_id = None;
            state.canvas_drag = Some(CanvasDrag::Pan { last_cursor: None });
            Task::none()
        }
        Message::StartDragBlock(block_id) => {
            if let Some(board) = state.active_board_mut() {
                if let Some(pos) = board.blocks.iter().position(|b| b.id == block_id) {
                    let block = board.blocks.remove(pos);
                    board.blocks.push(block);
                }
            }
            state.hovered_block_id = None;
            state.canvas_drag = Some(CanvasDrag::MoveBlock {
                block_id,
                last_cursor: None,
            });
            Task::none()
        }
        Message::StartResizeBlock(block_id) => {
            state.hovered_block_id = None;
            state.canvas_drag = Some(CanvasDrag::ResizeBlock {
                block_id,
                last_cursor: None,
            });
            Task::none()
        }
        Message::CanvasPointerMoved(position) => {
            enum DragDelta {
                Pan(f32, f32),
                MoveBlock(String, f32, f32),
                ResizeBlock(String, f32, f32),
            }

            let delta = match state.canvas_drag.as_mut() {
                Some(CanvasDrag::Pan { last_cursor }) => {
                    let prev = last_cursor.replace(position);
                    prev.map(|p| DragDelta::Pan(position.x - p.x, position.y - p.y))
                }
                Some(CanvasDrag::MoveBlock {
                    block_id,
                    last_cursor,
                }) => {
                    let prev = last_cursor.replace(position);
                    prev.map(|p| {
                        DragDelta::MoveBlock(block_id.clone(), position.x - p.x, position.y - p.y)
                    })
                }
                Some(CanvasDrag::ResizeBlock {
                    block_id,
                    last_cursor,
                }) => {
                    let prev = last_cursor.replace(position);
                    prev.map(|p| {
                        DragDelta::ResizeBlock(block_id.clone(), position.x - p.x, position.y - p.y)
                    })
                }
                None => None,
            };

            let mut connections_dirty = false;
            if let Some(delta) = delta {
                if let Some(board) = state.active_board_mut() {
                    let zoom = board.zoom;
                    match delta {
                        DragDelta::Pan(dx, dy) => {
                            board.pan_x += dx;
                            board.pan_y += dy;
                        }
                        DragDelta::MoveBlock(target_id, dx, dy) => {
                            if let Some(block) =
                                board.blocks.iter_mut().find(|b| b.id == target_id)
                            {
                                block.x += dx / zoom;
                                block.y += dy / zoom;
                                connections_dirty = true;
                            }
                        }
                        DragDelta::ResizeBlock(target_id, dx, dy) => {
                            if let Some(block) =
                                board.blocks.iter_mut().find(|b| b.id == target_id)
                            {
                                if resize_block_dimensions(block, dx, dy, zoom) {
                                    connections_dirty = true;
                                }
                            }
                        }
                    }
                }
            }
            if connections_dirty {
                state.bump_connections_revision();
            }
            Task::none()
        }
        Message::CommitCanvasPan(dx, dy) => {
            if dx.abs() > f32::EPSILON || dy.abs() > f32::EPSILON {
                if let Some(board) = state.active_board_mut() {
                    board.pan_x += dx;
                    board.pan_y += dy;
                }
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::CommitBlockMove(block_id, dx, dy) => {
            state.canvas_drag = None;
            let moved = if dx.abs() > f32::EPSILON || dy.abs() > f32::EPSILON {
                if let Some(board) = state.active_board_mut() {
                    let zoom = board.zoom;
                    let snap = board.snap_to_grid;
                    if let Some(block) = board.blocks.iter_mut().find(|b| b.id == block_id) {
                        let next_x = block.x + dx / zoom;
                        let next_y = block.y + dy / zoom;
                        let (final_x, final_y) = if snap {
                            (snap_to_grid(next_x), snap_to_grid(next_y))
                        } else {
                            (next_x, next_y)
                        };
                        if (final_x - block.x).abs() > f32::EPSILON
                            || (final_y - block.y).abs() > f32::EPSILON
                        {
                            block.x = final_x;
                            block.y = final_y;
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            };
            if moved {
                state.bump_connections_revision();
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::ResizeBlockBy(block_id, dx, dy) => {
            let resized = if let Some(board) = state.active_board_mut() {
                let zoom = board.zoom;
                if let Some(block) = board.blocks.iter_mut().find(|b| b.id == block_id) {
                    resize_block_dimensions(block, dx, dy, zoom)
                } else {
                    false
                }
            } else {
                false
            };
            if resized {
                state.bump_connections_revision();
            }
            Task::none()
        }
        Message::EndCanvasDrag => {
            if let Some(drag) = state.canvas_drag.take() {
                if let CanvasDrag::ResizeBlock { block_id, .. } = drag {
                    let snapped = if let Some(board) = state.active_board_mut() {
                        if board.snap_to_grid {
                            if let Some(block) =
                                board.blocks.iter_mut().find(|b| b.id == block_id)
                            {
                                snap_block_dimensions(block)
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    if snapped {
                        state.bump_connections_revision();
                    }
                }
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::ZoomCanvas(delta) => {
            let dy = match delta {
                mouse::ScrollDelta::Lines { y, .. } => y * 0.1,
                mouse::ScrollDelta::Pixels { y, .. } => y * 0.002,
            };
            if dy.abs() > f32::EPSILON {
                let changed = if let Some(board) = state.active_board_mut() {
                    let next_zoom = (board.zoom + dy).clamp(MIN_ZOOM, MAX_ZOOM);
                    if (next_zoom - board.zoom).abs() > f32::EPSILON {
                        board.zoom = next_zoom;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                if changed {
                    state.bump_connections_revision();
                    state.save_if_persistent();
                }
            }
            Task::none()
        }
        Message::ZoomIn => {
            let changed = if let Some(board) = state.active_board_mut() {
                let next_zoom = (board.zoom + 0.1).clamp(MIN_ZOOM, MAX_ZOOM);
                if (next_zoom - board.zoom).abs() > f32::EPSILON {
                    board.zoom = next_zoom;
                    true
                } else {
                    false
                }
            } else {
                false
            };
            if changed {
                state.bump_connections_revision();
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::ZoomOut => {
            let changed = if let Some(board) = state.active_board_mut() {
                let next_zoom = (board.zoom - 0.1).clamp(MIN_ZOOM, MAX_ZOOM);
                if (next_zoom - board.zoom).abs() > f32::EPSILON {
                    board.zoom = next_zoom;
                    true
                } else {
                    false
                }
            } else {
                false
            };
            if changed {
                state.bump_connections_revision();
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::ResetCanvasView => {
            let changed = if let Some(board) = state.active_board_mut() {
                board.pan_x = 0.0;
                board.pan_y = 0.0;
                board.zoom = 1.0;
                true
            } else {
                false
            };
            if changed {
                state.bump_connections_revision();
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::ToggleSnapToGrid => {
            let toggled = if let Some(board) = state.active_board_mut() {
                board.snap_to_grid = !board.snap_to_grid;
                true
            } else {
                false
            };
            if toggled {
                state.save_if_persistent();
            }
            Task::none()
        }
        Message::HoverBlock(block_id) => {
            state.hovered_block_id = block_id;
            Task::none()
        }
        Message::HoverBlockExit(block_id) => {
            if state.hovered_block_id.as_deref() == Some(block_id.as_str()) {
                state.hovered_block_id = None;
            }
            Task::none()
        }
        Message::ClickBlockPort(block_id, side) => {
            match state.pending_connection.take() {
                None => {
                    state.selected_connection_id = None;
                    state.pending_connection = Some((block_id, side));
                }
                Some((from_id, from_side)) => {
                    if from_id == block_id {
                        if from_side != side {
                            state.pending_connection = Some((block_id, side));
                        }
                    } else {
                        let conn_id = Uuid::new_v4().to_string();
                        let created = if let Some(board) = state.active_board_mut() {
                            board.connections.push(Connection {
                                id: conn_id.clone(),
                                from_block_id: from_id,
                                from_side,
                                to_block_id: block_id,
                                to_side: side,
                                curvature: 0.65,
                                style: ConnectionStyle::Solid,
                                has_arrow: true,
                                color: [0.72, 0.72, 0.72],
                            });
                            true
                        } else {
                            false
                        };
                        if created {
                            state.selected_connection_id = Some(conn_id);
                            state.bump_connections_revision();
                            state.save_if_persistent();
                        }
                    }
                }
            }
            Task::none()
        }
        Message::CancelPendingConnection => {
            state.pending_connection = None;
            Task::none()
        }
        Message::SelectConnection(conn_id) => {
            state.pending_connection = None;
            state.selected_connection_id = Some(conn_id);
            state.bump_connections_revision();
            Task::none()
        }
        Message::DeselectConnection => {
            if state.selected_connection_id.take().is_some() {
                state.bump_connections_revision();
            }
            Task::none()
        }
        Message::SetConnectionColor(rgb) => {
            if let Some(conn_id) = state.selected_connection_id.clone() {
                let updated = if let Some(board) = state.active_board_mut() {
                    if let Some(conn) = board.connections.iter_mut().find(|c| c.id == conn_id) {
                        conn.color = rgb;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                if updated {
                    state.bump_connections_revision();
                    state.save_if_persistent();
                }
            }
            Task::none()
        }
        Message::SetConnectionStyle(style) => {
            if let Some(conn_id) = state.selected_connection_id.clone() {
                let updated = if let Some(board) = state.active_board_mut() {
                    if let Some(conn) = board.connections.iter_mut().find(|c| c.id == conn_id) {
                        conn.style = style;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                if updated {
                    state.bump_connections_revision();
                    state.save_if_persistent();
                }
            }
            Task::none()
        }
        Message::ToggleConnectionArrow => {
            if let Some(conn_id) = state.selected_connection_id.clone() {
                let updated = if let Some(board) = state.active_board_mut() {
                    if let Some(conn) = board.connections.iter_mut().find(|c| c.id == conn_id) {
                        conn.has_arrow = !conn.has_arrow;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                if updated {
                    state.bump_connections_revision();
                    state.save_if_persistent();
                }
            }
            Task::none()
        }
        Message::SetConnectionCurvature(curvature) => {
            if let Some(conn_id) = state.selected_connection_id.clone() {
                let clamped = curvature.clamp(-1.0, 1.5);
                let updated = if let Some(board) = state.active_board_mut() {
                    if let Some(conn) = board.connections.iter_mut().find(|c| c.id == conn_id) {
                        conn.curvature = clamped;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                if updated {
                    state.bump_connections_revision();
                    state.save_if_persistent();
                }
            }
            Task::none()
        }
        Message::DeleteSelectedConnection => {
            if let Some(conn_id) = state.selected_connection_id.take() {
                let removed = if let Some(board) = state.active_board_mut() {
                    let before = board.connections.len();
                    board.connections.retain(|c| c.id != conn_id);
                    board.connections.len() != before
                } else {
                    false
                };
                if removed {
                    state.bump_connections_revision();
                    state.save_if_persistent();
                }
            }
            Task::none()
        }
        Message::CalendarPrevMonth => {
            if state.calendar_month <= 1 {
                state.calendar_month = 12;
                state.calendar_year -= 1;
            } else {
                state.calendar_month -= 1;
            }
            Task::none()
        }
        Message::CalendarNextMonth => {
            if state.calendar_month >= 12 {
                state.calendar_month = 1;
                state.calendar_year += 1;
            } else {
                state.calendar_month += 1;
            }
            Task::none()
        }
        Message::CalendarPrevDay => {
            let (y, m, d) = state.selected_day;
            let prev = shift_date(y, m, d, -1);
            state.selected_day = prev;
            state.calendar_year = prev.0;
            state.calendar_month = prev.1;
            Task::none()
        }
        Message::CalendarNextDay => {
            let (y, m, d) = state.selected_day;
            let next = shift_date(y, m, d, 1);
            state.selected_day = next;
            state.calendar_year = next.0;
            state.calendar_month = next.1;
            Task::none()
        }
        Message::CalendarPrevYear => {
            state.calendar_year -= 1;
            Task::none()
        }
        Message::CalendarNextYear => {
            state.calendar_year += 1;
            Task::none()
        }
        Message::CalendarToday => {
            let today = current_date();
            state.today = today;
            state.current_time_mins = current_time_minutes();
            state.calendar_year = today.0;
            state.calendar_month = today.1;
            state.selected_day = today;
            if state.calendar_view == CalendarView::Day {
                operation::scroll_to(
                    Id::new(DAY_TIMELINE_SCROLLABLE_ID),
                    operation::AbsoluteOffset {
                        x: None,
                        y: Some(day_timeline_scroll_y(state.current_time_mins)),
                    },
                )
            } else {
                Task::none()
            }
        }
        Message::SelectCalendarDay(year, month, day) => {
            state.today = current_date();
            state.current_time_mins = current_time_minutes();
            state.selected_day = (year, month, day);
            state.calendar_year = year;
            state.calendar_month = month;
            state.calendar_view = CalendarView::Day;
            operation::scroll_to(
                Id::new(DAY_TIMELINE_SCROLLABLE_ID),
                operation::AbsoluteOffset {
                    x: None,
                    y: Some(day_timeline_scroll_y(state.current_time_mins)),
                },
            )
        }
        Message::SelectCalendarMonth(year, month) => {
            state.calendar_year = year;
            state.calendar_month = month;
            state.calendar_view = CalendarView::Month;
            Task::none()
        }
        Message::SetCalendarView(view) => {
            state.calendar_view = view;
            if view == CalendarView::Day {
                state.today = current_date();
                state.current_time_mins = current_time_minutes();
                operation::scroll_to(
                    Id::new(DAY_TIMELINE_SCROLLABLE_ID),
                    operation::AbsoluteOffset {
                        x: None,
                        y: Some(day_timeline_scroll_y(state.current_time_mins)),
                    },
                )
            } else {
                Task::none()
            }
        }
        Message::CalendarTimeTick => {
            state.today = current_date();
            state.current_time_mins = current_time_minutes();
            Task::none()
        }
        Message::ToggleLightTheme(is_light) => {
            let next_theme = if is_light {
                AppTheme::Light
            } else {
                AppTheme::Dark
            };
            if next_theme != state.theme {
                let prev_palette = match state.theme {
                    AppTheme::Dark => Palette::dark(),
                    AppTheme::Light => Palette::light(),
                };
                let next_palette = match next_theme {
                    AppTheme::Dark => Palette::dark(),
                    AppTheme::Light => Palette::light(),
                };
                state.theme_transition = Some(ThemeTransition {
                    from_bg: prev_palette.window_bg,
                    edge_color: next_palette.accent_border,
                    started_at: Instant::now(),
                    progress: 0.0,
                });
                state.theme = next_theme;
                state.bump_connections_revision();
                if state.persist {
                    storage::save_theme(state.theme);
                }
            }
            Task::none()
        }
        Message::SetCornerRadius(radius) => {
            let clamped = radius.clamp(MIN_CORNER_RADIUS, MAX_CORNER_RADIUS);
            if (clamped - state.corner_radius).abs() > f32::EPSILON {
                state.corner_radius = clamped;
                if state.persist {
                    storage::save_corner_radius(clamped);
                }
            }
            Task::none()
        }
        Message::SetWeekStart(week_start) => {
            if state.week_start != week_start {
                state.week_start = week_start;
                if state.persist {
                    storage::save_week_start(week_start);
                }
            }
            Task::none()
        }
        Message::ThemeTransitionTick(now) => {
            if let Some(transition) = &mut state.theme_transition {
                let elapsed = now.saturating_duration_since(transition.started_at);
                let raw = (elapsed.as_secs_f32() / THEME_TRANSITION_DURATION_SECS).clamp(0.0, 1.0);
                if raw >= 1.0 {
                    state.theme_transition = None;
                } else {
                    transition.progress = ease_in_out_cubic(raw);
                }
            }
            Task::none()
        }
    }
}

// Build the application interface
fn view(state: &Planner) -> Element<'_, Message> {
    let radii = state.radii();
    let sidebar = sidebar(state.current_page, radii);

    let content = column![header(state), page_content(state.current_page, state),]
        .spacing(24)
        .padding(28)
        .width(Fill)
        .height(Fill);

    let base = container(
        row![container(sidebar).padding(10), content]
            .width(Fill)
            .height(Fill),
    )
    .width(Fill)
    .height(Fill)
    .style(|theme: &Theme| container::Style {
        background: Some(Background::Color(Palette::from_theme(theme).window_bg)),
        ..Default::default()
    });

    let overlay: Element<'_, Message> = if let Some(pending_id) = &state.pending_delete_board_id {
        let board_name = state
            .boards
            .iter()
            .find(|board| &board.id == pending_id)
            .map(|board| board.name.as_str())
            .unwrap_or("This board");

        stack![
            container(Space::new().width(Fill).height(Fill))
                .width(Fill)
                .height(Fill)
                .style(|theme: &Theme| container::Style {
                    background: Some(Background::Color(Palette::from_theme(theme).modal_backdrop)),
                    ..Default::default()
                }),
            container(delete_confirmation(board_name, radii))
                .width(Fill)
                .height(Fill)
                .center_x(Fill)
                .center_y(Fill),
        ]
        .into()
    } else if state.creating_board {
        stack![
            container(Space::new().width(Fill).height(Fill))
                .width(Fill)
                .height(Fill)
                .style(|theme: &Theme| container::Style {
                    background: Some(Background::Color(Palette::from_theme(theme).modal_backdrop)),
                    ..Default::default()
                }),
            container(create_board_modal(&state.new_board_name, radii))
                .width(Fill)
                .height(Fill)
                .center_x(Fill)
                .center_y(Fill),
        ]
        .into()
    } else if state.renaming_board_id.is_some() {
        stack![
            container(Space::new().width(Fill).height(Fill))
                .width(Fill)
                .height(Fill)
                .style(|theme: &Theme| container::Style {
                    background: Some(Background::Color(Palette::from_theme(theme).modal_backdrop)),
                    ..Default::default()
                }),
            container(rename_board_modal(&state.rename_board_name, radii))
                .width(Fill)
                .height(Fill)
                .center_x(Fill)
                .center_y(Fill),
        ]
        .into()
    } else if state.uploading_image {
        stack![
            container(Space::new().width(Fill).height(Fill))
                .width(Fill)
                .height(Fill)
                .style(|theme: &Theme| container::Style {
                    background: Some(Background::Color(Palette::from_theme(theme).modal_backdrop)),
                    ..Default::default()
                }),
            container(upload_image_modal(
                &state.upload_image_path,
                state.upload_image_error.as_deref(),
                radii,
            ))
            .width(Fill)
            .height(Fill)
            .center_x(Fill)
            .center_y(Fill),
        ]
        .into()
    } else if state.command_palette_open {
        stack![
            // Dimmed background
            container(Space::new().width(Fill).height(Fill))
                .width(Fill)
                .height(Fill)
                .style(|theme: &Theme| container::Style {
                    background: Some(Background::Color(Palette::from_theme(theme).modal_backdrop)),
                    ..Default::default()
                }),
            // Centred command palette
            container(command_palette(state))
                .width(Fill)
                .height(Fill)
                .center_x(Fill)
                .center_y(Fill),
        ]
        .into()
    } else {
        Space::new().into()
    };

    if let Some(transition) = &state.theme_transition {
        let slice_overlay: Element<'_, Message> = canvas(ThemeSliceOverlay {
            from_bg: transition.from_bg,
            edge_color: transition.edge_color,
            progress: transition.progress,
        })
        .width(Fill)
        .height(Fill)
        .into();

        stack![base, overlay, slice_overlay].into()
    } else {
        stack![base, overlay].into()
    }
}

fn ease_in_out_cubic(t: f32) -> f32 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

struct ThemeSliceOverlay {
    from_bg: Color,
    edge_color: Color,
    progress: f32,
}

impl canvas::Program<Message> for ThemeSliceOverlay {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        if w <= 0.0 || h <= 0.0 || self.progress >= 1.0 {
            return vec![frame.into_geometry()];
        }

        // Diagonal slice x + y = d sweeping from top-left (0, 0) to bottom-right (w, h).
        let d = self.progress.clamp(0.0, 1.0) * (w + h);
        let p_top = if d <= w {
            Point::new(d, 0.0)
        } else {
            Point::new(w, d - w)
        };
        let p_left = if d <= h {
            Point::new(0.0, d)
        } else {
            Point::new(d - h, h)
        };

        let unrevealed = canvas::Path::new(|builder| {
            builder.move_to(p_top);
            if d < w {
                builder.line_to(Point::new(w, 0.0));
            }
            builder.line_to(Point::new(w, h));
            if d < h {
                builder.line_to(Point::new(0.0, h));
            }
            builder.line_to(p_left);
            builder.close();
        });
        frame.fill(&unrevealed, self.from_bg);

        // Subtle luminous slice edge that fades in/out smoothly at the corners.
        let edge_alpha = (self.progress * (1.0 - self.progress) * 4.0).clamp(0.0, 1.0) * 0.65;
        if edge_alpha > 0.01 {
            let edge_path = canvas::Path::line(p_top, p_left);
            frame.stroke(
                &edge_path,
                canvas::Stroke {
                    style: canvas::Style::Solid(Color::from_rgba(
                        self.edge_color.r,
                        self.edge_color.g,
                        self.edge_color.b,
                        edge_alpha,
                    )),
                    width: 2.5,
                    line_cap: canvas::LineCap::Round,
                    ..canvas::Stroke::default()
                },
            );
        }

        vec![frame.into_geometry()]
    }
}

fn modal_container_style(theme: &Theme, radii: CornerRadii) -> container::Style {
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
}

fn surface_card_style(theme: &Theme, radii: CornerRadii) -> container::Style {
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
}

fn modal_input_style(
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
            radius: radii.sm.into(),
        },
        icon: p.text_muted,
        placeholder: p.text_subtle,
        value: p.text_primary,
        selection: p.selection,
    }
}

fn action_button_style(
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

fn secondary_button_style(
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

fn danger_button_style(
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

fn create_board_modal(name: &str, radii: CornerRadii) -> Element<'_, Message> {
    container(
        column![
            text("Create board").size(22),
            text("Enter a name for your new board.")
                .size(14)
                .style(|theme: &Theme| text::Style {
                    color: Some(Palette::from_theme(theme).text_muted),
                }),
            text_input("Board name...", name)
                .id(Id::new(CREATE_BOARD_INPUT_ID))
                .on_input(Message::NewBoardNameChanged)
                .on_submit(Message::ConfirmCreateBoard)
                .padding([10, 12])
                .size(15)
                .style(move |t, s| modal_input_style(t, s, radii)),
            row![
                Space::new().width(Fill),
                button(text("Cancel").size(14))
                    .on_press(Message::CancelCreateBoard)
                    .padding([10, 16])
                    .style(move |t, s| secondary_button_style(t, s, radii)),
                button(text("Create").size(14))
                    .on_press(Message::ConfirmCreateBoard)
                    .padding([10, 16])
                    .style(move |t, s| action_button_style(t, s, radii)),
            ]
            .spacing(10),
        ]
        .spacing(16)
        .padding(24),
    )
    .width(420)
    .style(move |t| modal_container_style(t, radii))
    .into()
}

fn rename_board_modal(name: &str, radii: CornerRadii) -> Element<'_, Message> {
    container(
        column![
            text("Rename board").size(22),
            text("Enter a new name for this board.")
                .size(14)
                .style(|theme: &Theme| text::Style {
                    color: Some(Palette::from_theme(theme).text_muted),
                }),
            text_input("Board name...", name)
                .id(Id::new(RENAME_BOARD_INPUT_ID))
                .on_input(Message::RenameBoardNameChanged)
                .on_submit(Message::ConfirmRenameBoard)
                .padding([10, 12])
                .size(15)
                .style(move |t, s| modal_input_style(t, s, radii)),
            row![
                Space::new().width(Fill),
                button(text("Cancel").size(14))
                    .on_press(Message::CancelRenameBoard)
                    .padding([10, 16])
                    .style(move |t, s| secondary_button_style(t, s, radii)),
                button(text("Save").size(14))
                    .on_press(Message::ConfirmRenameBoard)
                    .padding([10, 16])
                    .style(move |t, s| action_button_style(t, s, radii)),
            ]
            .spacing(10),
        ]
        .spacing(16)
        .padding(24),
    )
    .width(420)
    .style(move |t| modal_container_style(t, radii))
    .into()
}

fn upload_image_modal<'a>(
    path: &'a str,
    error: Option<&'a str>,
    radii: CornerRadii,
) -> Element<'a, Message> {
    let mut modal_col = column![
        text("Upload image").size(22),
        text("Choose a PNG, JPG, WebP, GIF, BMP, TIFF, or ICO image, or enter its file path.")
            .size(14)
            .style(|theme: &Theme| text::Style {
                color: Some(Palette::from_theme(theme).text_muted),
            }),
        row![
            text_input("Path to image file...", path)
                .id(Id::new(UPLOAD_IMAGE_INPUT_ID))
                .on_input(Message::UploadImagePathChanged)
                .on_submit(Message::ConfirmAddImageBlock)
                .padding([10, 12])
                .size(14)
                .width(Fill)
                .style(move |t, s| modal_input_style(t, s, radii)),
            button(text("Browse...").size(14))
                .on_press(Message::BrowseImageFile)
                .padding([10, 14])
                .style(move |t, s| action_button_style(t, s, radii)),
        ]
        .spacing(8)
        .align_y(Vertical::Center),
    ]
    .spacing(16)
    .padding(24);

    if let Some(err) = error {
        modal_col = modal_col.push(
            text(err)
                .size(13)
                .style(|theme: &Theme| text::Style {
                    color: Some(Palette::from_theme(theme).danger_text),
                }),
        );
    }

    modal_col = modal_col.push(
        row![
            Space::new().width(Fill),
            button(text("Cancel").size(14))
                .on_press(Message::CancelAddImageBlock)
                .padding([10, 16])
                .style(move |t, s| secondary_button_style(t, s, radii)),
            button(text("Add Image").size(14))
                .on_press(Message::ConfirmAddImageBlock)
                .padding([10, 16])
                .style(move |t, s| action_button_style(t, s, radii)),
        ]
        .spacing(10),
    );

    container(modal_col)
        .width(480)
        .style(move |t| modal_container_style(t, radii))
        .into()
}

fn delete_confirmation(board_name: &str, radii: CornerRadii) -> Element<'_, Message> {
    container(
        column![
            text("Delete board?").size(22),
            text(format!(
                "\"{}\" will be removed from this workspace.",
                board_name
            ))
            .size(14)
            .style(|theme: &Theme| text::Style {
                color: Some(Palette::from_theme(theme).text_muted),
            }),
            row![
                Space::new().width(Fill),
                button(text("Cancel").size(14))
                    .on_press(Message::CancelDeleteBoard)
                    .padding([10, 16])
                    .style(move |t, s| secondary_button_style(t, s, radii)),
                button(text("Delete").size(14))
                    .on_press(Message::ConfirmDeleteBoard)
                    .padding([10, 16])
                    .style(move |t, s| danger_button_style(t, s, radii)),
            ]
            .spacing(10),
        ]
        .spacing(16)
        .padding(24),
    )
    .width(420)
    .style(move |t| modal_container_style(t, radii))
    .into()
}

fn page_content(page: Page, state: &Planner) -> Element<'_, Message> {
    match page {
        Page::Home => home_page(state),
        Page::Boards => boards_page(state),
        Page::Board => board_page(state),
        Page::Planner => planner_page(state),
        Page::Settings => settings_page(state),
    }
}

fn recent_boards(boards: &[Board]) -> Vec<&Board> {
    let mut indexed: Vec<(usize, &Board)> = boards.iter().enumerate().collect();
    indexed.sort_by(|(idx_a, a), (idx_b, b)| {
        b.last_opened_at
            .cmp(&a.last_opened_at)
            .then_with(|| idx_b.cmp(idx_a))
    });
    indexed.into_iter().take(6).map(|(_, b)| b).collect()
}

fn home_page(state: &Planner) -> Element<'_, Message> {
    let radii = state.radii();
    let board_count = state.boards.len();
    let open_task_count: usize = state
        .boards
        .iter()
        .flat_map(|board| board.blocks.iter())
        .map(|block| match &block.content {
            BlockContent::TodoList { items, .. } => items.iter().filter(|i| !i.done).count(),
            BlockContent::Text { .. }
            | BlockContent::Table { .. }
            | BlockContent::Image { .. } => 0,
        })
        .sum();

    let recent = recent_boards(&state.boards);
    let recent_section: Element<'_, Message> = if recent.is_empty() {
        text("Your recent boards will appear here.")
            .size(15)
            .style(|theme: &Theme| text::Style {
                color: Some(Palette::from_theme(theme).text_muted),
            })
            .into()
    } else {
        let cards = recent.into_iter().map(|board| {
            let block_count = board.blocks.len();
            let subtitle = if block_count == 1 {
                String::from("1 block")
            } else {
                format!("{} blocks", block_count)
            };

            button(
                row![
                    text(&board.name).size(14).font(SEMIBOLD_FONT).width(Fill),
                    text(subtitle)
                        .size(13)
                        .style(|theme: &Theme| text::Style {
                            color: Some(Palette::from_theme(theme).text_muted),
                        }),
                    text("›")
                        .size(16)
                        .style(|theme: &Theme| text::Style {
                            color: Some(Palette::from_theme(theme).text_subtle),
                        }),
                ]
                .spacing(10)
                .align_y(Vertical::Center)
                .padding([10, 14]),
            )
            .on_press(Message::OpenBoard(board.id.clone()))
            .width(Fill)
            .padding(0)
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
                    text_color: p.text_primary,
                    border: Border {
                        color: border_color,
                        width: 1.0,
                        radius: radii.sm.into(),
                    },
                    ..button::Style::default()
                }
            })
            .into()
        });

        column(cards).spacing(8).into()
    };

    let boards_label = if board_count == 1 {
        "board in your workspace"
    } else {
        "boards in your workspace"
    };
    let tasks_label = if open_task_count == 1 {
        "task to complete"
    } else {
        "tasks to complete"
    };

    let overview_row = row![
        today_widget(state.today, radii),
        container(
            column![
                text("BOARDS")
                    .size(12)
                    .font(BOLD_FONT)
                    .style(|theme: &Theme| text::Style {
                        color: Some(Palette::from_theme(theme).text_subtle),
                    }),
                text(board_count.to_string()).size(34).font(BOLD_FONT),
                text(boards_label)
                    .size(14)
                    .style(|theme: &Theme| text::Style {
                        color: Some(Palette::from_theme(theme).text_muted),
                    }),
            ]
            .spacing(4)
            .padding(18)
        )
        .width(Fill)
        .height(Fill)
        .style(move |t| surface_card_style(t, radii)),
        container(
            column![
                text("OPEN TASKS")
                    .size(12)
                    .font(BOLD_FONT)
                    .style(|theme: &Theme| text::Style {
                        color: Some(Palette::from_theme(theme).text_subtle),
                    }),
                text(open_task_count.to_string()).size(34).font(BOLD_FONT),
                text(tasks_label)
                    .size(14)
                    .style(|theme: &Theme| text::Style {
                        color: Some(Palette::from_theme(theme).text_muted),
                    }),
            ]
            .spacing(4)
            .padding(18)
        )
        .width(Fill)
        .height(Fill)
        .style(move |t| surface_card_style(t, radii)),
    ]
    .spacing(16)
    .height(124);

    scrollable(
        column![
            text("An overview of your workspace.")
                .size(14)
                .style(|theme: &Theme| text::Style {
                    color: Some(Palette::from_theme(theme).text_muted),
                }),
            overview_row,
            container(
                column![
                    text("Recent boards").size(16).font(SEMIBOLD_FONT),
                    container(Space::new().width(Fill).height(1))
                        .width(Fill)
                        .style(|theme: &Theme| container::Style {
                            background: Some(Background::Color(
                                Palette::from_theme(theme).border_subtle,
                            )),
                            ..Default::default()
                        }),
                    recent_section,
                ]
                .spacing(12)
                .padding(18)
            )
            .width(Fill)
            .style(move |t| surface_card_style(t, radii))
        ]
        .spacing(16)
        .padding([0, 4]),
    )
    .height(Fill)
    .width(Fill)
    .into()
}

fn boards_page(state: &Planner) -> Element<'_, Message> {
    let radii = state.radii();
    let board_cards = state.boards.iter().map(|board| {
        let block_count = board.blocks.len();
        let meta = if block_count == 1 {
            String::from("1 block")
        } else {
            format!("{} blocks", block_count)
        };
        let subtitle = if board.description.trim().is_empty() {
            meta
        } else {
            board.description.clone()
        };

        button(
            column![
                text(&board.name).size(16).font(SEMIBOLD_FONT),
                text(subtitle)
                    .size(13)
                    .style(|theme: &Theme| text::Style {
                        color: Some(Palette::from_theme(theme).text_muted),
                    }),
                Space::new().height(4),
                row![
                    button(text("Rename").size(12).font(SEMIBOLD_FONT))
                        .on_press(Message::RequestRenameBoard(board.id.clone()))
                        .padding([6, 10])
                        .style(move |t, s| secondary_button_style(t, s, radii)),
                    button(text("Delete").size(12).font(SEMIBOLD_FONT))
                        .on_press(Message::RequestDeleteBoard(board.id.clone()))
                        .padding([6, 10])
                        .style(move |t, s| danger_button_style(t, s, radii)),
                ]
                .spacing(8),
            ]
            .spacing(6)
            .padding(16),
        )
        .on_press(Message::OpenBoard(board.id.clone()))
        .width(230)
        .padding(0)
        .style(move |theme: &Theme, status| {
            let p = Palette::from_theme(theme);
            let (background, border_color) = match status {
                button::Status::Hovered | button::Status::Pressed => {
                    (p.button_secondary_hover, p.border_strong)
                }
                _ => (p.surface, p.border),
            };

            button::Style {
                background: Some(Background::Color(background)),
                text_color: p.text_primary,
                border: Border {
                    color: border_color,
                    width: 1.0,
                    radius: radii.lg.into(),
                },
                ..button::Style::default()
            }
        })
        .into()
    });

    let cards = grid(board_cards).spacing(16);

    scrollable(
        column![
            row![
                text("Manage and open your whiteboard workspaces.")
                    .size(14)
                    .style(|theme: &Theme| text::Style {
                        color: Some(Palette::from_theme(theme).text_muted),
                    })
                    .width(Fill),
                button(text("+ Create Board").size(13).font(SEMIBOLD_FONT))
                    .on_press(Message::CreateBoard)
                    .padding([8, 14])
                    .style(move |t, s| action_button_style(t, s, radii)),
            ]
            .spacing(12)
            .align_y(Vertical::Center),
            cards,
        ]
        .spacing(16)
        .padding([0, 4]),
    )
    .width(Fill)
    .height(Fill)
    .into()
}

fn board_page(state: &Planner) -> Element<'_, Message> {
    let radii = state.radii();
    if let Some(board) = state
        .selected_board_id
        .as_deref()
        .and_then(|id| state.boards.iter().find(|board| board.id == id))
    {
        board_canvas(state, board)
    } else {
        container(
            column![
                text("Board not found.").size(18),
                button(text("← Back to Boards").size(14))
                    .on_press(Message::Navigate(Page::Boards))
                    .padding([10, 16])
                    .style(move |t, s| action_button_style(t, s, radii)),
            ]
            .spacing(12),
        )
        .width(Fill)
        .height(Fill)
        .center_x(Fill)
        .center_y(Fill)
        .into()
    }
}

fn planner_page(state: &Planner) -> Element<'_, Message> {
    match state.calendar_view {
        CalendarView::Month => monthly_calendar(
            state.calendar_year,
            state.calendar_month,
            state.today,
            state.week_start,
            state.radii(),
        ),
        CalendarView::Day => daily_calendar(
            state.selected_day,
            state.today,
            state.current_time_mins,
            state.radii(),
        ),
        CalendarView::Year => yearly_calendar(
            state.calendar_year,
            state.today,
            state.week_start,
            state.radii(),
        ),
    }
}

fn segmented_choice_button_style(
    theme: &Theme,
    status: button::Status,
    is_selected: bool,
    radius: border::Radius,
) -> button::Style {
    let p = Palette::from_theme(theme);
    let background = if is_selected {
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
        text_color: if is_selected {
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

fn settings_page(state: &Planner) -> Element<'_, Message> {
    let is_light = state.theme.is_light();
    let radii = state.radii();
    let week_start = state.week_start;
    let seg_radius = radii.xs;

    let week_start_control = container(
        row![
            button(text("Monday").size(13).font(SEMIBOLD_FONT))
                .on_press(Message::SetWeekStart(WeekStart::Monday))
                .padding([6, 14])
                .style(move |theme, status| {
                    segmented_choice_button_style(
                        theme,
                        status,
                        week_start == WeekStart::Monday,
                        border::Radius {
                            top_left: seg_radius,
                            bottom_left: seg_radius,
                            top_right: 0.0,
                            bottom_right: 0.0,
                        },
                    )
                }),
            button(text("Sunday").size(13).font(SEMIBOLD_FONT))
                .on_press(Message::SetWeekStart(WeekStart::Sunday))
                .padding([6, 14])
                .style(move |theme, status| {
                    segmented_choice_button_style(
                        theme,
                        status,
                        week_start == WeekStart::Sunday,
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
    });

    let appearance_card = container(
        column![
            text("Appearance").size(16).font(SEMIBOLD_FONT),
            row![
                column![
                    text("Theme").size(14).font(SEMIBOLD_FONT),
                    text("Switch between light and dark theme.")
                        .size(13)
                        .style(|theme: &Theme| text::Style {
                            color: Some(Palette::from_theme(theme).text_muted),
                        }),
                ]
                .spacing(4)
                .width(Fill),
                row![
                    text("Dark").size(13).font(SEMIBOLD_FONT).style(move |theme: &Theme| {
                        let p = Palette::from_theme(theme);
                        text::Style {
                            color: Some(if !is_light {
                                p.text_primary
                            } else {
                                p.text_muted
                            }),
                        }
                    }),
                    toggler(is_light).on_toggle(Message::ToggleLightTheme),
                    text("Light").size(13).font(SEMIBOLD_FONT).style(move |theme: &Theme| {
                        let p = Palette::from_theme(theme);
                        text::Style {
                            color: Some(if is_light {
                                p.text_primary
                            } else {
                                p.text_muted
                            }),
                        }
                    }),
                ]
                .spacing(10)
                .align_y(Vertical::Center),
            ]
            .spacing(16)
            .align_y(Vertical::Center),
            row![
                column![
                    text("Corner rounding").size(14).font(SEMIBOLD_FONT),
                    text("Adjust how rounded cards, buttons, and inputs appear.")
                        .size(13)
                        .style(|theme: &Theme| text::Style {
                            color: Some(Palette::from_theme(theme).text_muted),
                        }),
                ]
                .spacing(4)
                .width(Fill),
                row![
                    slider(
                        MIN_CORNER_RADIUS..=MAX_CORNER_RADIUS,
                        state.corner_radius,
                        Message::SetCornerRadius,
                    )
                    .step(1.0_f32)
                    .width(160),
                    text(format!("{} px", state.corner_radius.round() as i32))
                        .size(13)
                        .font(SEMIBOLD_FONT)
                        .width(44)
                        .style(|theme: &Theme| text::Style {
                            color: Some(Palette::from_theme(theme).text_secondary),
                        }),
                ]
                .spacing(12)
                .align_y(Vertical::Center),
            ]
            .spacing(16)
            .align_y(Vertical::Center),
            container(Space::new().width(Fill).height(1))
                .width(Fill)
                .style(|theme: &Theme| container::Style {
                    background: Some(Background::Color(Palette::from_theme(theme).border_subtle)),
                    ..Default::default()
                }),
            text("Planner").size(16).font(SEMIBOLD_FONT),
            row![
                column![
                    text("First day of the week").size(14).font(SEMIBOLD_FONT),
                    text("Choose whether the planner week starts on Monday or Sunday.")
                        .size(13)
                        .style(|theme: &Theme| text::Style {
                            color: Some(Palette::from_theme(theme).text_muted),
                        }),
                ]
                .spacing(4)
                .width(Fill),
                week_start_control,
            ]
            .spacing(16)
            .align_y(Vertical::Center),
        ]
        .spacing(18)
        .padding(20),
    )
    .width(Fill)
    .style(move |t| surface_card_style(t, radii));

    scrollable(
        column![
            text("Manage your application preferences.")
                .size(14)
                .style(|theme: &Theme| text::Style {
                    color: Some(Palette::from_theme(theme).text_muted),
                }),
            appearance_card,
        ]
        .spacing(16)
        .padding([0, 4]),
    )
    .width(Fill)
    .height(Fill)
    .into()
}

fn subscription(state: &Planner) -> Subscription<Message> {
    let confirm_open = state.pending_delete_board_id.is_some();
    let create_open = state.creating_board && !confirm_open;
    let rename_open = state.renaming_board_id.is_some() && !confirm_open && !create_open;
    let upload_open = state.uploading_image && !confirm_open && !create_open && !rename_open;
    let palette_open = state.command_palette_open
        && !confirm_open
        && !create_open
        && !rename_open
        && !upload_open;
    let pending_conn = state.pending_connection.is_some()
        && !confirm_open
        && !create_open
        && !rename_open
        && !upload_open
        && !palette_open;
    let selected_conn = state.selected_connection_id.is_some()
        && !confirm_open
        && !create_open
        && !rename_open
        && !upload_open
        && !palette_open
        && !pending_conn;

    let keyboard_sub = keyboard::listen()
        .with((
            palette_open,
            confirm_open,
            create_open,
            rename_open,
            upload_open,
            pending_conn,
            selected_conn,
        ))
        .filter_map(
            |(
                (
                    palette_open,
                    confirm_open,
                    create_open,
                    rename_open,
                    upload_open,
                    pending_conn,
                    selected_conn,
                ),
                event,
            )| match event {
                keyboard::Event::KeyPressed {
                    key: Key::Named(Named::Escape),
                    ..
                } if confirm_open => Some(Message::CancelDeleteBoard),

                keyboard::Event::KeyPressed {
                    key: Key::Named(Named::Escape),
                    ..
                } if create_open => Some(Message::CancelCreateBoard),

                keyboard::Event::KeyPressed {
                    key: Key::Named(Named::Escape),
                    ..
                } if rename_open => Some(Message::CancelRenameBoard),

                keyboard::Event::KeyPressed {
                    key: Key::Named(Named::Escape),
                    ..
                } if upload_open => Some(Message::CancelAddImageBlock),

                keyboard::Event::KeyPressed {
                    key: Key::Named(Named::Escape),
                    ..
                } if palette_open => Some(Message::CloseCommandPalette),

            keyboard::Event::KeyPressed {
                key: Key::Named(Named::Escape),
                ..
            } if pending_conn => Some(Message::CancelPendingConnection),

            keyboard::Event::KeyPressed {
                key: Key::Named(Named::Escape),
                ..
            } if selected_conn => Some(Message::DeselectConnection),

            keyboard::Event::KeyPressed {
                key: Key::Named(Named::ArrowDown),
                ..
            } if palette_open => Some(Message::CommandPaletteSelectNext),

            keyboard::Event::KeyPressed {
                key: Key::Named(Named::ArrowUp),
                ..
            } if palette_open => Some(Message::CommandPaletteSelectPrevious),

            keyboard::Event::KeyPressed {
                key: Key::Named(Named::Enter),
                ..
            } if palette_open => Some(Message::CommandPaletteExecuteSelected),

            keyboard::Event::KeyPressed {
                key: Key::Character(character),
                modifiers,
                ..
            } if palette_open
                && modifiers.control()
                && (character.eq_ignore_ascii_case("j")
                    || character.eq_ignore_ascii_case("n")) =>
            {
                Some(Message::CommandPaletteSelectNext)
            }

            keyboard::Event::KeyPressed {
                key: Key::Character(character),
                modifiers,
                ..
            } if palette_open
                && modifiers.control()
                && (character.eq_ignore_ascii_case("k")
                    || character.eq_ignore_ascii_case("p")) =>
            {
                Some(Message::CommandPaletteSelectPrevious)
            }

            keyboard::Event::KeyPressed {
                key: Key::Character(character),
                modifiers,
                ..
            } if !palette_open && modifiers.control() && character.eq_ignore_ascii_case("k") => {
                Some(Message::OpenCommandPalette)
            }

            _ => None,
        });

    let anim_sub = if state.theme_transition.is_some() {
        window::frames().map(Message::ThemeTransitionTick)
    } else {
        Subscription::none()
    };

    let clock_sub = if state.current_page == Page::Planner
        && state.calendar_view == CalendarView::Day
    {
        time::every(Duration::from_secs(30)).map(|_| Message::CalendarTimeTick)
    } else {
        Subscription::none()
    };

    Subscription::batch([keyboard_sub, anim_sub, clock_sub])
}

// Information associated with each page
impl Page {
    fn title(self) -> &'static str {
        match self {
            Page::Home => "Home",
            Page::Boards => "Boards",
            Page::Board => "Board",
            Page::Planner => "Planner",
            Page::Settings => "Settings",
        }
    }
}

fn main() -> iced::Result {
    iced::application(Planner::new, update, view)
        .title("Scaffold")
        .window_size(iced::Size::new(1100.0, 700.0))
        .theme(|state: &Planner| state.theme.to_iced_theme())
        .subscription(subscription)
        .run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_palette_navigation_wraps_around() {
        let mut state = Planner::default();
        let _ = update(&mut state, Message::OpenCommandPalette);
        assert!(state.command_palette_open);
        assert_eq!(state.command_palette_selected, 0);

        let _ = update(&mut state, Message::CommandPaletteSelectPrevious);
        assert_eq!(state.command_palette_selected, 5);

        let _ = update(&mut state, Message::CommandPaletteSelectNext);
        assert_eq!(state.command_palette_selected, 0);

        let _ = update(&mut state, Message::CommandPaletteSelectNext);
        assert_eq!(state.command_palette_selected, 1);
    }

    #[test]
    fn command_palette_filter_resets_selection_and_executes() {
        let mut state = Planner::default();
        let _ = update(&mut state, Message::OpenCommandPalette);
        let _ = update(&mut state, Message::CommandPaletteSelectNext);
        assert_eq!(state.command_palette_selected, 1);

        let _ = update(
            &mut state,
            Message::CommandPaletteQueryChanged(String::from("plan")),
        );
        assert_eq!(state.command_palette_selected, 0);

        let _ = update(&mut state, Message::CommandPaletteExecuteSelected);
        assert_eq!(state.current_page, Page::Planner);
        assert_eq!(state.calendar_view, CalendarView::Month);
        assert!(!state.command_palette_open);
        assert!(state.command_query.is_empty());
        assert_eq!(state.command_palette_selected, 0);

        // Open Planner directly in Today's Day view via command palette
        state.selected_day = (2020, 1, 1);
        let _ = update(&mut state, Message::OpenCommandPalette);
        let _ = update(
            &mut state,
            Message::CommandPaletteQueryChanged(String::from("planner (today)")),
        );
        let _ = update(&mut state, Message::CommandPaletteExecuteSelected);
        assert_eq!(state.current_page, Page::Planner);
        assert_eq!(state.calendar_view, CalendarView::Day);
        assert_eq!(state.selected_day, state.today);
        assert!(!state.command_palette_open);

        // Open Planner in Year view via command palette
        let _ = update(&mut state, Message::OpenCommandPalette);
        let _ = update(
            &mut state,
            Message::CommandPaletteQueryChanged(String::from("planner (year")),
        );
        let _ = update(&mut state, Message::CommandPaletteExecuteSelected);
        assert_eq!(state.current_page, Page::Planner);
        assert_eq!(state.calendar_view, CalendarView::Year);
        assert!(!state.command_palette_open);
    }

    #[test]
    fn command_palette_empty_results_do_not_panic() {
        let mut state = Planner::default();
        let _ = update(&mut state, Message::OpenCommandPalette);
        let _ = update(
            &mut state,
            Message::CommandPaletteQueryChanged(String::from("zzzz")),
        );

        let _ = update(&mut state, Message::CommandPaletteSelectNext);
        let _ = update(&mut state, Message::CommandPaletteSelectPrevious);
        let _ = update(&mut state, Message::CommandPaletteExecuteSelected);

        assert!(state.command_palette_open);
        assert_eq!(state.current_page, Page::Home);
        assert_eq!(state.command_palette_selected, 0);
    }

    #[test]
    fn open_and_close_board_page() {
        let mut state = Planner::default();
        let _ = update(&mut state, Message::CreateBoard);
        let _ = update(
            &mut state,
            Message::NewBoardNameChanged(String::from("Sprint 1")),
        );
        let _ = update(&mut state, Message::ConfirmCreateBoard);
        let board_id = state.boards[0].id.clone();

        let _ = update(&mut state, Message::OpenBoard(board_id.clone()));
        assert_eq!(state.current_page, Page::Board);
        assert_eq!(state.selected_board_id.as_deref(), Some(board_id.as_str()));
        assert_eq!(state.current_page.title(), "Board");

        let _ = update(&mut state, Message::Navigate(Page::Boards));
        assert_eq!(state.current_page, Page::Boards);
        assert_eq!(state.selected_board_id, None);
    }

    #[test]
    fn create_board_popup_creates_named_board() {
        let mut state = Planner::default();
        let _ = update(&mut state, Message::CreateBoard);
        assert!(state.creating_board);
        assert!(state.boards.is_empty());

        let _ = update(
            &mut state,
            Message::NewBoardNameChanged(String::from("  Product Roadmap  ")),
        );
        let _ = update(&mut state, Message::ConfirmCreateBoard);

        assert!(!state.creating_board);
        assert!(state.new_board_name.is_empty());
        assert_eq!(state.boards.len(), 1);
        assert_eq!(state.boards[0].name, "Product Roadmap");
    }

    #[test]
    fn create_board_popup_defaults_empty_name_and_can_cancel() {
        let mut state = Planner::default();
        let _ = update(&mut state, Message::CreateBoard);
        let _ = update(
            &mut state,
            Message::NewBoardNameChanged(String::from("Temp")),
        );
        let _ = update(&mut state, Message::CancelCreateBoard);
        assert!(!state.creating_board);
        assert!(state.new_board_name.is_empty());
        assert!(state.boards.is_empty());

        let _ = update(&mut state, Message::CreateBoard);
        let _ = update(&mut state, Message::ConfirmCreateBoard);
        assert_eq!(state.boards.len(), 1);
        assert_eq!(state.boards[0].name, "Untitled Board");
    }

    #[test]
    fn whiteboard_blocks_move_resize_edit_and_delete() {
        let mut state = Planner::default();
        let _ = update(&mut state, Message::CreateBoard);
        let _ = update(&mut state, Message::ConfirmCreateBoard);
        let board_id = state.boards[0].id.clone();
        let _ = update(&mut state, Message::OpenBoard(board_id));

        // Add text block and todo block
        let _ = update(&mut state, Message::AddTextBlock);
        let _ = update(&mut state, Message::AddTodoBlock);
        assert_eq!(state.boards[0].blocks.len(), 2);

        let text_id = state.boards[0].blocks[0].id.clone();
        let todo_id = state.boards[0].blocks[1].id.clone();
        assert!(state.text_editors.contains_key(&text_id));

        // Edit title and todo items
        let _ = update(
            &mut state,
            Message::UpdateBlockTitle(text_id.clone(), String::from("Ideas")),
        );
        let _ = update(
            &mut state,
            Message::UpdateTodoDraft(todo_id.clone(), String::from("Build canvas")),
        );
        let _ = update(&mut state, Message::AddTodoItem(todo_id.clone()));

        if let BlockContent::TodoList { items, .. } = &state.boards[0].blocks[1].content {
            assert_eq!(items.len(), 1);
            assert_eq!(items[0].text, "Build canvas");
            assert!(!items[0].done);
            let item_id = items[0].id.clone();
            let _ = update(
                &mut state,
                Message::ToggleTodoItem(todo_id.clone(), item_id.clone(), true),
            );
            let _ = update(
                &mut state,
                Message::UpdateTodoItemText(
                    todo_id.clone(),
                    item_id.clone(),
                    String::from("Ship canvas"),
                ),
            );
            let _ = update(&mut state, Message::DeleteTodoItem(todo_id.clone(), item_id));
        } else {
            panic!("expected todo block");
        }

        // Move and resize text block
        let start_x = state.boards[0].blocks[0].x;
        let start_w = state.boards[0].blocks[0].width;
        let _ = update(&mut state, Message::StartDragBlock(text_id.clone()));
        let _ = update(&mut state, Message::CanvasPointerMoved(Point::new(10.0, 20.0)));
        let _ = update(&mut state, Message::CanvasPointerMoved(Point::new(60.0, 50.0)));
        let _ = update(&mut state, Message::EndCanvasDrag);
        let moved = state.boards[0]
            .blocks
            .iter()
            .find(|b| b.id == text_id)
            .unwrap();
        assert!((moved.x - (start_x + 50.0)).abs() < 0.01);

        let _ = update(&mut state, Message::StartResizeBlock(text_id.clone()));
        let _ = update(&mut state, Message::CanvasPointerMoved(Point::new(100.0, 100.0)));
        let _ = update(&mut state, Message::CanvasPointerMoved(Point::new(140.0, 120.0)));
        let _ = update(&mut state, Message::EndCanvasDrag);
        let resized = state.boards[0]
            .blocks
            .iter()
            .find(|b| b.id == text_id)
            .unwrap();
        assert!((resized.width - (start_w + 40.0)).abs() < 0.01);

        // Pan, zoom, reset
        let _ = update(&mut state, Message::StartPanCanvas);
        let _ = update(&mut state, Message::CanvasPointerMoved(Point::new(0.0, 0.0)));
        let _ = update(&mut state, Message::CanvasPointerMoved(Point::new(25.0, -15.0)));
        let _ = update(&mut state, Message::EndCanvasDrag);
        assert!((state.boards[0].pan_x - 25.0).abs() < 0.01);
        assert!((state.boards[0].pan_y + 15.0).abs() < 0.01);

        let _ = update(&mut state, Message::ZoomIn);
        assert!(state.boards[0].zoom > 1.0);
        let _ = update(&mut state, Message::ResetCanvasView);
        assert_eq!(state.boards[0].pan_x, 0.0);
        assert_eq!(state.boards[0].pan_y, 0.0);
        assert_eq!(state.boards[0].zoom, 1.0);

        // Delete block
        let _ = update(&mut state, Message::DeleteBlock(text_id.clone()));
        assert_eq!(state.boards[0].blocks.len(), 1);
        assert!(!state.text_editors.contains_key(&text_id));
    }

    #[test]
    fn connections_create_style_curve_and_cleanup_on_block_delete() {
        let mut state = Planner::default();
        let _ = update(&mut state, Message::CreateBoard);
        let _ = update(&mut state, Message::ConfirmCreateBoard);
        let board_id = state.boards[0].id.clone();
        let _ = update(&mut state, Message::OpenBoard(board_id));

        let _ = update(&mut state, Message::AddTextBlock);
        let _ = update(&mut state, Message::AddTodoBlock);
        let b1 = state.boards[0].blocks[0].id.clone();
        let b2 = state.boards[0].blocks[1].id.clone();

        let _ = update(&mut state, Message::ClickBlockPort(b1.clone(), BlockSide::Right));
        assert_eq!(state.pending_connection, Some((b1.clone(), BlockSide::Right)));

        let _ = update(&mut state, Message::ClickBlockPort(b2.clone(), BlockSide::Left));
        assert_eq!(state.pending_connection, None);
        assert_eq!(state.boards[0].connections.len(), 1);
        assert!(state.selected_connection_id.is_some());

        let _ = update(&mut state, Message::SetConnectionColor([0.38, 0.65, 0.92]));
        let _ = update(&mut state, Message::SetConnectionStyle(ConnectionStyle::Dotted));
        let _ = update(&mut state, Message::ToggleConnectionArrow);
        let _ = update(&mut state, Message::SetConnectionCurvature(1.1));

        let conn = &state.boards[0].connections[0];
        assert_eq!(conn.color, [0.38, 0.65, 0.92]);
        assert_eq!(conn.style, ConnectionStyle::Dotted);
        assert!(!conn.has_arrow);
        assert!((conn.curvature - 1.1).abs() < 0.001);

        // Deleting a connected block cleans up its connections
        let _ = update(&mut state, Message::DeleteBlock(b1));
        assert!(state.boards[0].connections.is_empty());
        assert_eq!(state.selected_connection_id, None);
    }

    #[test]
    fn recent_boards_orders_by_most_recently_opened() {
        let mut b1 = Board::new(String::from("1"), String::from("Alpha"));
        b1.last_opened_at = 100;
        let mut b2 = Board::new(String::from("2"), String::from("Beta"));
        b2.last_opened_at = 300;
        let mut b3 = Board::new(String::from("3"), String::from("Gamma"));
        b3.last_opened_at = 200;

        let boards = [b1, b2, b3];
        let recent = recent_boards(&boards);
        let names: Vec<&str> = recent.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, vec!["Beta", "Gamma", "Alpha"]);
    }

    #[test]
    fn calendar_month_navigation_wraps_years() {
        let mut state = Planner::default();
        state.calendar_year = 2026;
        state.calendar_month = 12;

        let _ = update(&mut state, Message::CalendarNextMonth);
        assert_eq!((state.calendar_year, state.calendar_month), (2027, 1));

        let _ = update(&mut state, Message::CalendarPrevMonth);
        assert_eq!((state.calendar_year, state.calendar_month), (2026, 12));
    }

    #[test]
    fn calendar_daily_view_selection_and_day_navigation() {
        let mut state = Planner::default();
        assert_eq!(state.calendar_view, CalendarView::Month);

        let _ = update(&mut state, Message::SelectCalendarDay(2026, 12, 31));
        assert_eq!(state.calendar_view, CalendarView::Day);
        assert_eq!(state.selected_day, (2026, 12, 31));
        assert_eq!((state.calendar_year, state.calendar_month), (2026, 12));

        let _ = update(&mut state, Message::CalendarNextDay);
        assert_eq!(state.selected_day, (2027, 1, 1));
        assert_eq!((state.calendar_year, state.calendar_month), (2027, 1));

        let _ = update(&mut state, Message::CalendarPrevDay);
        assert_eq!(state.selected_day, (2026, 12, 31));
        assert_eq!((state.calendar_year, state.calendar_month), (2026, 12));

        let _ = update(&mut state, Message::SetCalendarView(CalendarView::Month));
        assert_eq!(state.calendar_view, CalendarView::Month);
    }

    #[test]
    fn calendar_year_view_navigation_and_month_selection() {
        let mut state = Planner::default();
        state.calendar_year = 2026;
        state.calendar_month = 12;

        let _ = update(&mut state, Message::SetCalendarView(CalendarView::Year));
        assert_eq!(state.calendar_view, CalendarView::Year);

        let _ = update(&mut state, Message::CalendarNextYear);
        assert_eq!(state.calendar_year, 2027);

        let _ = update(&mut state, Message::CalendarPrevYear);
        assert_eq!(state.calendar_year, 2026);

        let _ = update(&mut state, Message::SelectCalendarMonth(2026, 4));
        assert_eq!(state.calendar_view, CalendarView::Month);
        assert_eq!((state.calendar_year, state.calendar_month), (2026, 4));
    }

    #[test]
    fn table_block_rename_board_and_command_palette_open_board() {
        let mut state = Planner::default();
        let _ = update(&mut state, Message::CreateBoard);
        let _ = update(
            &mut state,
            Message::NewBoardNameChanged(String::from("Old Name")),
        );
        let _ = update(&mut state, Message::ConfirmCreateBoard);
        let board_id = state.boards[0].id.clone();

        // Rename board
        let _ = update(&mut state, Message::RequestRenameBoard(board_id.clone()));
        assert_eq!(state.rename_board_name, "Old Name");
        let _ = update(
            &mut state,
            Message::RenameBoardNameChanged(String::from("Design System")),
        );
        let _ = update(&mut state, Message::ConfirmRenameBoard);
        assert_eq!(state.boards[0].name, "Design System");
        assert_eq!(state.renaming_board_id, None);

        // Open board via command palette ("Open Board: Design System")
        let _ = update(&mut state, Message::OpenCommandPalette);
        let _ = update(
            &mut state,
            Message::CommandPaletteQueryChanged(String::from("Open Board: Design")),
        );
        let _ = update(&mut state, Message::CommandPaletteExecuteSelected);
        assert_eq!(state.current_page, Page::Board);
        assert_eq!(state.selected_board_id.as_deref(), Some(board_id.as_str()));

        // Add and edit table block
        let _ = update(&mut state, Message::AddTableBlock);
        assert_eq!(state.boards[0].blocks.len(), 1);
        let table_id = state.boards[0].blocks[0].id.clone();
        let _ = update(
            &mut state,
            Message::UpdateTableHeader(table_id.clone(), 0, String::from("Feature")),
        );
        let _ = update(
            &mut state,
            Message::UpdateTableCell(table_id.clone(), 0, 0, String::from("Tables")),
        );
        let _ = update(&mut state, Message::AddTableRow(table_id.clone()));
        let _ = update(&mut state, Message::AddTableColumn(table_id.clone()));

        if let BlockContent::Table { headers, rows, .. } = &state.boards[0].blocks[0].content {
            assert_eq!(headers.len(), 4);
            assert_eq!(headers[0], "Feature");
            assert_eq!(rows.len(), 3);
            assert_eq!(rows[0][0], "Tables");
        } else {
            panic!("expected table block");
        }
    }

    #[test]
    fn viewport_commit_pan_move_and_resize_messages() {
        let mut state = Planner::default();
        let _ = update(&mut state, Message::CreateBoard);
        let _ = update(&mut state, Message::ConfirmCreateBoard);
        let board_id = state.boards[0].id.clone();
        let _ = update(&mut state, Message::OpenBoard(board_id));
        let _ = update(&mut state, Message::AddTextBlock);
        state.boards[0].zoom = 2.0;

        let block_id = state.boards[0].blocks[0].id.clone();
        let start_x = state.boards[0].blocks[0].x;
        let start_y = state.boards[0].blocks[0].y;
        let start_w = state.boards[0].blocks[0].width;
        let start_h = state.boards[0].blocks[0].height;
        let rev_before = state.connections_revision;

        // Commit pan
        let _ = update(&mut state, Message::CommitCanvasPan(120.0, -45.0));
        assert!((state.boards[0].pan_x - 120.0).abs() < 0.01);
        assert!((state.boards[0].pan_y + 45.0).abs() < 0.01);

        // Start and commit block move (scaled by zoom = 2.0)
        let _ = update(&mut state, Message::StartDragBlock(block_id.clone()));
        assert!(matches!(state.canvas_drag, Some(CanvasDrag::MoveBlock { .. })));
        let _ = update(&mut state, Message::CommitBlockMove(block_id.clone(), 100.0, 50.0));
        assert!(state.canvas_drag.is_none());
        assert!((state.boards[0].blocks[0].x - (start_x + 50.0)).abs() < 0.01);
        assert!((state.boards[0].blocks[0].y - (start_y + 25.0)).abs() < 0.01);
        assert!(state.connections_revision > rev_before);

        // Coalesced resize delta (scaled by zoom = 2.0)
        let rev_before_resize = state.connections_revision;
        let _ = update(&mut state, Message::StartResizeBlock(block_id.clone()));
        let _ = update(&mut state, Message::ResizeBlockBy(block_id.clone(), 80.0, 40.0));
        let _ = update(&mut state, Message::EndCanvasDrag);
        assert!(state.canvas_drag.is_none());
        assert!((state.boards[0].blocks[0].width - (start_w + 40.0)).abs() < 0.01);
        assert!((state.boards[0].blocks[0].height - (start_h + 20.0)).abs() < 0.01);
        assert!(state.connections_revision > rev_before_resize);
    }

    #[test]
    fn settings_theme_toggle_switches_between_dark_and_light() {
        let mut state = Planner::default();
        assert_eq!(state.theme, AppTheme::Dark);
        assert!(!state.theme.is_light());

        let rev = state.connections_revision;
        let _ = update(&mut state, Message::ToggleLightTheme(true));
        assert_eq!(state.theme, AppTheme::Light);
        assert!(state.theme.is_light());
        assert_eq!(state.theme.to_iced_theme(), Theme::Light);
        assert!(state.connections_revision > rev);
        assert!(state.theme_transition.is_some());

        // Mid-animation tick advances progress between 0 and 1
        let start = state.theme_transition.as_ref().unwrap().started_at;
        let _ = update(
            &mut state,
            Message::ThemeTransitionTick(start + std::time::Duration::from_millis(210)),
        );
        let mid_progress = state.theme_transition.as_ref().unwrap().progress;
        assert!(mid_progress > 0.0 && mid_progress < 1.0);

        // Final tick clears the transition
        let _ = update(
            &mut state,
            Message::ThemeTransitionTick(start + std::time::Duration::from_millis(500)),
        );
        assert!(state.theme_transition.is_none());

        let _ = update(&mut state, Message::ToggleLightTheme(false));
        assert_eq!(state.theme, AppTheme::Dark);
        assert_eq!(state.theme.to_iced_theme(), Theme::Dark);
        assert!(state.theme_transition.is_some());
    }

    #[test]
    fn image_block_upload_aspect_locked_resize_move_and_connections() {
        let temp_path = std::env::temp_dir().join(format!(
            "scaffold_test_img_{}.png",
            Uuid::new_v4()
        ));
        let img = image::RgbaImage::new(800, 400);
        img.save(&temp_path).expect("save temp png");

        let mut state = Planner::default();
        let _ = update(&mut state, Message::CreateBoard);
        let _ = update(&mut state, Message::ConfirmCreateBoard);
        let board_id = state.boards[0].id.clone();
        let _ = update(&mut state, Message::OpenBoard(board_id));
        let _ = update(&mut state, Message::AddTextBlock);
        let text_id = state.boards[0].blocks[0].id.clone();

        // Open upload prompt and verify error on missing file
        let _ = update(&mut state, Message::RequestAddImageBlock);
        assert!(state.uploading_image);
        let _ = update(
            &mut state,
            Message::UploadImagePathChanged(String::from("/nonexistent/file.png")),
        );
        let _ = update(&mut state, Message::ConfirmAddImageBlock);
        assert!(state.uploading_image);
        assert!(state.upload_image_error.is_some());

        // Upload real 800x400 (2:1) PNG
        let path_str = temp_path.to_string_lossy().into_owned();
        let _ = update(&mut state, Message::UploadImagePathChanged(path_str.clone()));
        let _ = update(&mut state, Message::ConfirmAddImageBlock);
        assert!(!state.uploading_image);
        assert!(state.upload_image_error.is_none());
        assert_eq!(state.boards[0].blocks.len(), 2);

        let img_block = &state.boards[0].blocks[1];
        let img_id = img_block.id.clone();
        assert!(state.image_handles.contains_key(&img_id));
        assert!((img_block.width - 360.0).abs() < 0.01);
        assert!((img_block.height - 180.0).abs() < 0.01);

        // Move image block
        let start_x = img_block.x;
        let _ = update(&mut state, Message::StartDragBlock(img_id.clone()));
        let _ = update(&mut state, Message::CommitBlockMove(img_id.clone(), 50.0, 30.0));
        let moved = state.boards[0].blocks.iter().find(|b| b.id == img_id).unwrap();
        assert!((moved.x - (start_x + 50.0)).abs() < 0.01);

        // Aspect-ratio locked resize (2:1 preserved even with mismatched dx/dy)
        let _ = update(&mut state, Message::StartResizeBlock(img_id.clone()));
        let _ = update(&mut state, Message::ResizeBlockBy(img_id.clone(), 100.0, 10.0));
        let _ = update(&mut state, Message::EndCanvasDrag);
        let resized = state.boards[0].blocks.iter().find(|b| b.id == img_id).unwrap();
        assert!((resized.width - 460.0).abs() < 0.01);
        assert!((resized.height - 230.0).abs() < 0.01);

        // Create connection between text block and image block
        let _ = update(&mut state, Message::ClickBlockPort(text_id, BlockSide::Right));
        let _ = update(&mut state, Message::ClickBlockPort(img_id.clone(), BlockSide::Left));
        assert_eq!(state.boards[0].connections.len(), 1);

        // Deleting image block cleans up handle and connection
        let _ = update(&mut state, Message::DeleteBlock(img_id.clone()));
        assert!(!state.image_handles.contains_key(&img_id));
        assert!(state.boards[0].connections.is_empty());

        let _ = std::fs::remove_file(&temp_path);
    }

    #[test]
    fn settings_corner_radius_slider_clamps_and_scales_radii() {
        let mut state = Planner::default();
        assert_eq!(state.corner_radius, DEFAULT_CORNER_RADIUS);
        assert_eq!(state.radii(), CornerRadii::from_base(10.0));

        let _ = update(&mut state, Message::SetCornerRadius(0.0));
        assert_eq!(state.corner_radius, 0.0);
        assert_eq!(state.radii().lg, 0.0);
        assert_eq!(state.radii().sm, 0.0);

        let _ = update(&mut state, Message::SetCornerRadius(99.0));
        assert_eq!(state.corner_radius, MAX_CORNER_RADIUS);
        assert_eq!(state.radii().lg, 24.0);
        assert_eq!(state.radii().sm, 16.0);
    }

    #[test]
    fn settings_week_start_switches_between_sunday_and_monday() {
        let mut state = Planner::default();
        assert_eq!(state.week_start, WeekStart::Sunday);

        let _ = update(&mut state, Message::SetWeekStart(WeekStart::Monday));
        assert_eq!(state.week_start, WeekStart::Monday);

        let _ = update(&mut state, Message::SetWeekStart(WeekStart::Sunday));
        assert_eq!(state.week_start, WeekStart::Sunday);
    }

    #[test]
    fn snap_to_grid_toggle_snaps_new_moved_and_resized_blocks() {
        let mut state = Planner::default();
        let _ = update(&mut state, Message::CreateBoard);
        let _ = update(&mut state, Message::ConfirmCreateBoard);
        let board_id = state.boards[0].id.clone();
        let _ = update(&mut state, Message::OpenBoard(board_id));

        assert!(!state.boards[0].snap_to_grid);
        let _ = update(&mut state, Message::ToggleSnapToGrid);
        assert!(state.boards[0].snap_to_grid);

        // New block placed at raw (48.0, 48.0) snaps to (40.0, 40.0) for GRID_SIZE = 20.0
        let _ = update(&mut state, Message::AddTextBlock);
        let block = &state.boards[0].blocks[0];
        let block_id = block.id.clone();
        assert!((block.x - 40.0).abs() < 0.01);
        assert!((block.y - 40.0).abs() < 0.01);

        // Move block with non-grid delta -> snaps to nearest grid intersection
        let _ = update(&mut state, Message::StartDragBlock(block_id.clone()));
        let _ = update(&mut state, Message::CommitBlockMove(block_id.clone(), 33.0, 14.0));
        let block = &state.boards[0].blocks[0];
        assert!((block.x - 80.0).abs() < 0.01);
        assert!((block.y - 60.0).abs() < 0.01);

        // Resize block with non-grid delta -> snaps on drag end
        let _ = update(&mut state, Message::StartResizeBlock(block_id.clone()));
        let _ = update(&mut state, Message::ResizeBlockBy(block_id.clone(), 27.0, 13.0));
        let _ = update(&mut state, Message::EndCanvasDrag);
        let block = &state.boards[0].blocks[0];
        assert!((block.width - 300.0).abs() < 0.01);
        assert!((block.height - 220.0).abs() < 0.01);

        // Turning snap off allows free-form movement again
        let _ = update(&mut state, Message::ToggleSnapToGrid);
        assert!(!state.boards[0].snap_to_grid);
        let _ = update(&mut state, Message::StartDragBlock(block_id.clone()));
        let _ = update(&mut state, Message::CommitBlockMove(block_id.clone(), 7.0, 9.0));
        let block = &state.boards[0].blocks[0];
        assert!((block.x - 87.0).abs() < 0.01);
        assert!((block.y - 69.0).abs() < 0.01);
    }
}
