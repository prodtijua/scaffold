#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlockSide {
    Top,
    Right,
    Bottom,
    Left,
}

impl BlockSide {
    pub(crate) fn normal(self) -> (f32, f32) {
        match self {
            BlockSide::Top => (0.0, -1.0),
            BlockSide::Right => (1.0, 0.0),
            BlockSide::Bottom => (0.0, 1.0),
            BlockSide::Left => (-1.0, 0.0),
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            BlockSide::Top => "top",
            BlockSide::Right => "right",
            BlockSide::Bottom => "bottom",
            BlockSide::Left => "left",
        }
    }

    pub(crate) fn from_str(s: &str) -> Option<Self> {
        match s {
            "top" => Some(BlockSide::Top),
            "right" => Some(BlockSide::Right),
            "bottom" => Some(BlockSide::Bottom),
            "left" => Some(BlockSide::Left),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConnectionStyle {
    Solid,
    Dotted,
    Dashed,
}

impl ConnectionStyle {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            ConnectionStyle::Solid => "solid",
            ConnectionStyle::Dotted => "dotted",
            ConnectionStyle::Dashed => "dashed",
        }
    }

    pub(crate) fn from_str(s: &str) -> Option<Self> {
        match s {
            "solid" => Some(ConnectionStyle::Solid),
            "dotted" => Some(ConnectionStyle::Dotted),
            "dashed" => Some(ConnectionStyle::Dashed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Connection {
    pub id: String,
    pub from_block_id: String,
    pub from_side: BlockSide,
    pub to_block_id: String,
    pub to_side: BlockSide,
    pub curvature: f32,
    pub style: ConnectionStyle,
    pub has_arrow: bool,
    pub color: [f32; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TodoItem {
    pub id: String,
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum BlockContent {
    Text {
        title: String,
        body: String,
    },
    TodoList {
        title: String,
        items: Vec<TodoItem>,
        draft: String,
    },
    Table {
        title: String,
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Image {
        path: String,
        natural_width: u32,
        natural_height: u32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CanvasBlock {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub content: BlockContent,
}

impl CanvasBlock {
    pub(crate) fn anchor_point(&self, side: BlockSide) -> (f32, f32) {
        match side {
            BlockSide::Top => (self.x + self.width * 0.5, self.y),
            BlockSide::Right => (self.x + self.width, self.y + self.height * 0.5),
            BlockSide::Bottom => (self.x + self.width * 0.5, self.y + self.height),
            BlockSide::Left => (self.x, self.y + self.height * 0.5),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Board {
    pub id: String,
    pub name: String,
    pub description: String,
    pub blocks: Vec<CanvasBlock>,
    pub connections: Vec<Connection>,
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
    pub snap_to_grid: bool,
    pub last_opened_at: u64,
}

impl Board {
    pub(crate) fn new(id: String, name: String) -> Self {
        Self {
            id,
            name,
            description: String::new(),
            blocks: Vec::new(),
            connections: Vec::new(),
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            snap_to_grid: false,
            last_opened_at: 0,
        }
    }
}
