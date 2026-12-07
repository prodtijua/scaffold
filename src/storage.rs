use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::components::WeekStart;
use crate::models::{
    BlockContent, BlockSide, Board, CanvasBlock, Connection, ConnectionStyle, TodoItem,
};
use crate::theme::{AppTheme, DEFAULT_CORNER_RADIUS, MAX_CORNER_RADIUS, MIN_CORNER_RADIUS};

fn data_dir() -> PathBuf {
    if let Ok(xdg_data_home) = env::var("XDG_DATA_HOME") {
        if !xdg_data_home.is_empty() {
            return PathBuf::from(xdg_data_home).join("scaffold");
        }
    }

    if let Ok(home) = env::var("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("scaffold");
        }
    }

    PathBuf::from(".")
}

pub(crate) fn storage_path() -> PathBuf {
    let dir = data_dir();
    if dir == Path::new(".") {
        PathBuf::from("scaffold_boards.json")
    } else {
        dir.join("boards.json")
    }
}

pub(crate) fn theme_path() -> PathBuf {
    let dir = data_dir();
    if dir == Path::new(".") {
        PathBuf::from("scaffold_theme.txt")
    } else {
        dir.join("theme.txt")
    }
}

pub(crate) fn load_theme() -> AppTheme {
    fs::read_to_string(theme_path())
        .ok()
        .and_then(|s| AppTheme::from_str(&s))
        .unwrap_or_default()
}

pub(crate) fn save_theme(theme: AppTheme) {
    let path = theme_path();
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }
    let _ = fs::write(path, theme.as_str());
}

pub(crate) fn corner_radius_path() -> PathBuf {
    let dir = data_dir();
    if dir == Path::new(".") {
        PathBuf::from("scaffold_corner_radius.txt")
    } else {
        dir.join("corner_radius.txt")
    }
}

pub(crate) fn load_corner_radius() -> f32 {
    fs::read_to_string(corner_radius_path())
        .ok()
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(MIN_CORNER_RADIUS, MAX_CORNER_RADIUS))
        .unwrap_or(DEFAULT_CORNER_RADIUS)
}

pub(crate) fn save_corner_radius(radius: f32) {
    let path = corner_radius_path();
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }
    let safe = radius.clamp(MIN_CORNER_RADIUS, MAX_CORNER_RADIUS);
    let _ = fs::write(path, format!("{}", safe));
}

pub(crate) fn week_start_path() -> PathBuf {
    let dir = data_dir();
    if dir == Path::new(".") {
        PathBuf::from("scaffold_week_start.txt")
    } else {
        dir.join("week_start.txt")
    }
}

pub(crate) fn load_week_start() -> WeekStart {
    fs::read_to_string(week_start_path())
        .ok()
        .and_then(|s| WeekStart::from_str(&s))
        .unwrap_or_default()
}

pub(crate) fn save_week_start(week_start: WeekStart) {
    let path = week_start_path();
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }
    let _ = fs::write(path, week_start.as_str());
}

pub(crate) fn load_boards() -> Vec<Board> {
    load_boards_from_path(&storage_path())
}

pub(crate) fn save_boards(boards: &[Board]) {
    let _ = save_boards_to_path(&storage_path(), boards);
}

pub(crate) fn load_boards_from_path(path: &Path) -> Vec<Board> {
    let Ok(contents) = fs::read_to_string(path) else {
        return Vec::new();
    };

    deserialize_boards(&contents).unwrap_or_default()
}

pub(crate) fn save_boards_to_path(path: &Path, boards: &[Board]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let json = serialize_boards(boards);
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, json)?;
    fs::rename(&tmp_path, path)?;
    Ok(())
}

pub(crate) fn serialize_boards(boards: &[Board]) -> String {
    let mut out = String::from("[\n");
    for (i, board) in boards.iter().enumerate() {
        if i > 0 {
            out.push_str(",\n");
        }
        write_board(&mut out, board);
    }
    out.push_str("\n]\n");
    out
}

fn write_board(out: &mut String, board: &Board) {
    out.push_str("  {\n");
    write_field_str(out, 4, "id", &board.id, true);
    write_field_str(out, 4, "name", &board.name, true);
    write_field_str(out, 4, "description", &board.description, true);
    write_field_f32(out, 4, "pan_x", board.pan_x, true);
    write_field_f32(out, 4, "pan_y", board.pan_y, true);
    write_field_f32(out, 4, "zoom", board.zoom, true);
    write_field_bool(out, 4, "snap_to_grid", board.snap_to_grid, true);
    write_field_u64(out, 4, "last_opened_at", board.last_opened_at, true);
    out.push_str("    \"blocks\": [");
    if !board.blocks.is_empty() {
        out.push('\n');
        for (j, block) in board.blocks.iter().enumerate() {
            if j > 0 {
                out.push_str(",\n");
            }
            write_block(out, block);
        }
        out.push_str("\n    ");
    }
    out.push_str("],\n");
    out.push_str("    \"connections\": [");
    if !board.connections.is_empty() {
        out.push('\n');
        for (j, conn) in board.connections.iter().enumerate() {
            if j > 0 {
                out.push_str(",\n");
            }
            write_connection(out, conn);
        }
        out.push_str("\n    ");
    }
    out.push_str("]\n");
    out.push_str("  }");
}

fn write_connection(out: &mut String, conn: &Connection) {
    out.push_str("      {\n");
    write_field_str(out, 8, "id", &conn.id, true);
    write_field_str(out, 8, "from_block_id", &conn.from_block_id, true);
    write_field_str(out, 8, "from_side", conn.from_side.as_str(), true);
    write_field_str(out, 8, "to_block_id", &conn.to_block_id, true);
    write_field_str(out, 8, "to_side", conn.to_side.as_str(), true);
    write_field_f32(out, 8, "curvature", conn.curvature, true);
    write_field_str(out, 8, "style", conn.style.as_str(), true);
    write_field_bool(out, 8, "has_arrow", conn.has_arrow, true);
    write_field_f32(out, 8, "color_r", conn.color[0], true);
    write_field_f32(out, 8, "color_g", conn.color[1], true);
    write_field_f32(out, 8, "color_b", conn.color[2], false);
    out.push_str("      }");
}

fn write_block(out: &mut String, block: &CanvasBlock) {
    out.push_str("      {\n");
    write_field_str(out, 8, "id", &block.id, true);
    write_field_f32(out, 8, "x", block.x, true);
    write_field_f32(out, 8, "y", block.y, true);
    write_field_f32(out, 8, "width", block.width, true);
    write_field_f32(out, 8, "height", block.height, true);
    match &block.content {
        BlockContent::Text { title, body } => {
            write_field_str(out, 8, "kind", "text", true);
            write_field_str(out, 8, "title", title, true);
            write_field_str(out, 8, "body", body, false);
        }
        BlockContent::TodoList { title, items, .. } => {
            write_field_str(out, 8, "kind", "todo", true);
            write_field_str(out, 8, "title", title, true);
            out.push_str("        \"items\": [");
            if !items.is_empty() {
                out.push('\n');
                for (k, item) in items.iter().enumerate() {
                    if k > 0 {
                        out.push_str(",\n");
                    }
                    out.push_str("          {\n");
                    write_field_str(out, 12, "id", &item.id, true);
                    write_field_str(out, 12, "text", &item.text, true);
                    write_field_bool(out, 12, "done", item.done, false);
                    out.push_str("          }");
                }
                out.push_str("\n        ");
            }
            out.push_str("]\n");
        }
        BlockContent::Table {
            title,
            headers,
            rows,
        } => {
            write_field_str(out, 8, "kind", "table", true);
            write_field_str(out, 8, "title", title, true);
            out.push_str("        \"headers\": [");
            for (h_idx, header) in headers.iter().enumerate() {
                if h_idx > 0 {
                    out.push_str(", ");
                }
                write_json_string(out, header);
            }
            out.push_str("],\n");
            out.push_str("        \"rows\": [");
            if !rows.is_empty() {
                out.push('\n');
                for (r_idx, row_vals) in rows.iter().enumerate() {
                    if r_idx > 0 {
                        out.push_str(",\n");
                    }
                    out.push_str("          [");
                    for (c_idx, cell) in row_vals.iter().enumerate() {
                        if c_idx > 0 {
                            out.push_str(", ");
                        }
                        write_json_string(out, cell);
                    }
                    out.push(']');
                }
                out.push_str("\n        ");
            }
            out.push_str("]\n");
        }
        BlockContent::Image {
            path,
            natural_width,
            natural_height,
        } => {
            write_field_str(out, 8, "kind", "image", true);
            write_field_str(out, 8, "path", path, true);
            write_field_u64(out, 8, "natural_width", *natural_width as u64, true);
            write_field_u64(out, 8, "natural_height", *natural_height as u64, false);
        }
    }
    out.push_str("      }");
}

fn write_indent(out: &mut String, indent: usize) {
    for _ in 0..indent {
        out.push(' ');
    }
}

fn write_field_str(out: &mut String, indent: usize, key: &str, value: &str, comma: bool) {
    write_indent(out, indent);
    out.push('"');
    out.push_str(key);
    out.push_str("\": ");
    write_json_string(out, value);
    if comma {
        out.push(',');
    }
    out.push('\n');
}

fn write_field_f32(out: &mut String, indent: usize, key: &str, value: f32, comma: bool) {
    let safe_value = if value.is_finite() { value } else { 0.0 };
    write_indent(out, indent);
    out.push('"');
    out.push_str(key);
    out.push_str("\": ");
    out.push_str(&safe_value.to_string());
    if comma {
        out.push(',');
    }
    out.push('\n');
}

fn write_field_u64(out: &mut String, indent: usize, key: &str, value: u64, comma: bool) {
    write_indent(out, indent);
    out.push('"');
    out.push_str(key);
    out.push_str("\": ");
    out.push_str(&value.to_string());
    if comma {
        out.push(',');
    }
    out.push('\n');
}

fn write_field_bool(out: &mut String, indent: usize, key: &str, value: bool, comma: bool) {
    write_indent(out, indent);
    out.push('"');
    out.push_str(key);
    out.push_str("\": ");
    out.push_str(if value { "true" } else { "false" });
    if comma {
        out.push(',');
    }
    out.push('\n');
}

fn write_json_string(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[derive(Debug)]
enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    Str(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    fn as_object(&self) -> Option<&[(String, JsonValue)]> {
        match self {
            JsonValue::Object(entries) => Some(entries),
            _ => None,
        }
    }

    fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            JsonValue::Array(items) => Some(items),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            JsonValue::Str(s) => Some(s),
            _ => None,
        }
    }

    fn as_f32(&self) -> Option<f32> {
        match self {
            JsonValue::Number(n) if n.is_finite() => Some(*n as f32),
            _ => None,
        }
    }

    fn as_u64(&self) -> Option<u64> {
        match self {
            JsonValue::Number(n) if n.is_finite() && *n >= 0.0 => Some(*n as u64),
            _ => None,
        }
    }

    fn as_bool(&self) -> Option<bool> {
        match self {
            JsonValue::Bool(b) => Some(*b),
            _ => None,
        }
    }
}

fn get_field<'a>(obj: &'a [(String, JsonValue)], key: &str) -> Option<&'a JsonValue> {
    obj.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

pub(crate) fn deserialize_boards(input: &str) -> Option<Vec<Board>> {
    let mut parser = JsonParser::new(input);
    let root = parser.parse_value()?;
    let arr = root.as_array()?;

    let mut boards = Vec::new();
    for item in arr {
        if let Some(board) = parse_board(item) {
            boards.push(board);
        }
    }
    Some(boards)
}

fn parse_board(val: &JsonValue) -> Option<Board> {
    let obj = val.as_object()?;
    let id = get_field(obj, "id")?.as_str()?.to_string();
    let name = get_field(obj, "name")?.as_str()?.to_string();
    let description = get_field(obj, "description")
        .and_then(JsonValue::as_str)
        .unwrap_or("")
        .to_string();
    let pan_x = get_field(obj, "pan_x")
        .and_then(JsonValue::as_f32)
        .unwrap_or(0.0);
    let pan_y = get_field(obj, "pan_y")
        .and_then(JsonValue::as_f32)
        .unwrap_or(0.0);
    let zoom = get_field(obj, "zoom")
        .and_then(JsonValue::as_f32)
        .unwrap_or(1.0)
        .clamp(0.4, 2.5);
    let snap_to_grid = get_field(obj, "snap_to_grid")
        .and_then(JsonValue::as_bool)
        .unwrap_or(false);
    let last_opened_at = get_field(obj, "last_opened_at")
        .and_then(JsonValue::as_u64)
        .unwrap_or(0);

    let mut blocks = Vec::new();
    if let Some(raw_blocks) = get_field(obj, "blocks").and_then(JsonValue::as_array) {
        for raw_block in raw_blocks {
            if let Some(block) = parse_block(raw_block) {
                blocks.push(block);
            }
        }
    }

    let mut connections = Vec::new();
    if let Some(raw_conns) = get_field(obj, "connections").and_then(JsonValue::as_array) {
        for raw_conn in raw_conns {
            if let Some(conn) = parse_connection(raw_conn) {
                connections.push(conn);
            }
        }
    }

    Some(Board {
        id,
        name,
        description,
        blocks,
        connections,
        pan_x,
        pan_y,
        zoom,
        snap_to_grid,
        last_opened_at,
    })
}

fn parse_connection(val: &JsonValue) -> Option<Connection> {
    let obj = val.as_object()?;
    let id = get_field(obj, "id")?.as_str()?.to_string();
    let from_block_id = get_field(obj, "from_block_id")?.as_str()?.to_string();
    let from_side = BlockSide::from_str(get_field(obj, "from_side")?.as_str()?)?;
    let to_block_id = get_field(obj, "to_block_id")?.as_str()?.to_string();
    let to_side = BlockSide::from_str(get_field(obj, "to_side")?.as_str()?)?;
    let curvature = get_field(obj, "curvature")
        .and_then(JsonValue::as_f32)
        .unwrap_or(0.65)
        .clamp(-1.0, 1.5);
    let style = get_field(obj, "style")
        .and_then(JsonValue::as_str)
        .and_then(ConnectionStyle::from_str)
        .unwrap_or(ConnectionStyle::Solid);
    let has_arrow = get_field(obj, "has_arrow")
        .and_then(JsonValue::as_bool)
        .unwrap_or(true);
    let r = get_field(obj, "color_r")
        .and_then(JsonValue::as_f32)
        .unwrap_or(0.72)
        .clamp(0.0, 1.0);
    let g = get_field(obj, "color_g")
        .and_then(JsonValue::as_f32)
        .unwrap_or(0.72)
        .clamp(0.0, 1.0);
    let b = get_field(obj, "color_b")
        .and_then(JsonValue::as_f32)
        .unwrap_or(0.72)
        .clamp(0.0, 1.0);

    Some(Connection {
        id,
        from_block_id,
        from_side,
        to_block_id,
        to_side,
        curvature,
        style,
        has_arrow,
        color: [r, g, b],
    })
}

fn parse_block(val: &JsonValue) -> Option<CanvasBlock> {
    let obj = val.as_object()?;
    let id = get_field(obj, "id")?.as_str()?.to_string();
    let x = get_field(obj, "x").and_then(JsonValue::as_f32).unwrap_or(40.0);
    let y = get_field(obj, "y").and_then(JsonValue::as_f32).unwrap_or(40.0);
    let kind = get_field(obj, "kind")?.as_str()?;
    let raw_width = get_field(obj, "width")
        .and_then(JsonValue::as_f32)
        .unwrap_or(280.0);
    let raw_height = get_field(obj, "height")
        .and_then(JsonValue::as_f32)
        .unwrap_or(200.0);
    let (width, height) = if kind == "image" {
        (raw_width.max(24.0), raw_height.max(24.0))
    } else {
        (raw_width.max(180.0), raw_height.max(130.0))
    };
    let title = get_field(obj, "title")
        .and_then(JsonValue::as_str)
        .unwrap_or("")
        .to_string();

    let content = match kind {
        "text" => {
            let body = get_field(obj, "body")
                .and_then(JsonValue::as_str)
                .unwrap_or("")
                .to_string();
            BlockContent::Text { title, body }
        }
        "todo" => {
            let mut items = Vec::new();
            if let Some(raw_items) = get_field(obj, "items").and_then(JsonValue::as_array) {
                for raw_item in raw_items {
                    if let Some(item_obj) = raw_item.as_object() {
                        if let Some(item_id) = get_field(item_obj, "id").and_then(JsonValue::as_str) {
                            let text = get_field(item_obj, "text")
                                .and_then(JsonValue::as_str)
                                .unwrap_or("")
                                .to_string();
                            let done = get_field(item_obj, "done")
                                .and_then(JsonValue::as_bool)
                                .unwrap_or(false);
                            items.push(TodoItem {
                                id: item_id.to_string(),
                                text,
                                done,
                            });
                        }
                    }
                }
            }
            BlockContent::TodoList {
                title,
                items,
                draft: String::new(),
            }
        }
        "table" => {
            let mut headers: Vec<String> = get_field(obj, "headers")
                .and_then(JsonValue::as_array)
                .map(|arr| {
                    arr.iter()
                        .map(|v| v.as_str().unwrap_or("").to_string())
                        .collect()
                })
                .unwrap_or_default();
            if headers.is_empty() {
                headers.push(String::from("Column 1"));
            }
            let col_count = headers.len();
            let mut rows: Vec<Vec<String>> = get_field(obj, "rows")
                .and_then(JsonValue::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(JsonValue::as_array)
                        .map(|row_arr| {
                            let mut cells: Vec<String> = row_arr
                                .iter()
                                .map(|v| v.as_str().unwrap_or("").to_string())
                                .collect();
                            cells.resize(col_count, String::new());
                            cells
                        })
                        .collect()
                })
                .unwrap_or_default();
            if rows.is_empty() {
                rows.push(vec![String::new(); col_count]);
            }
            BlockContent::Table {
                title,
                headers,
                rows,
            }
        }
        "image" => {
            let path = get_field(obj, "path")?.as_str()?.to_string();
            let natural_width = get_field(obj, "natural_width")
                .and_then(JsonValue::as_u64)
                .unwrap_or(width.round().max(1.0) as u64)
                .max(1) as u32;
            let natural_height = get_field(obj, "natural_height")
                .and_then(JsonValue::as_u64)
                .unwrap_or(height.round().max(1.0) as u64)
                .max(1) as u32;
            BlockContent::Image {
                path,
                natural_width,
                natural_height,
            }
        }
        _ => return None,
    };

    Some(CanvasBlock {
        id,
        x,
        y,
        width,
        height,
        content,
    })
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\n' | b'\r' | b'\t') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Option<JsonValue> {
        self.skip_whitespace();
        match self.peek()? {
            b'"' => self.parse_string().map(JsonValue::Str),
            b'[' => self.parse_array(),
            b'{' => self.parse_object(),
            b't' => self.expect_literal(b"true").map(|_| JsonValue::Bool(true)),
            b'f' => self
                .expect_literal(b"false")
                .map(|_| JsonValue::Bool(false)),
            b'n' => self.expect_literal(b"null").map(|_| JsonValue::Null),
            b'-' | b'0'..=b'9' => self.parse_number().map(JsonValue::Number),
            _ => None,
        }
    }

    fn expect_literal(&mut self, lit: &[u8]) -> Option<()> {
        if self.bytes.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            Some(())
        } else {
            None
        }
    }

    fn parse_string(&mut self) -> Option<String> {
        if self.peek()? != b'"' {
            return None;
        }
        self.pos += 1;

        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            match b {
                b'"' => return Some(out),
                b'\\' => {
                    let esc = *self.bytes.get(self.pos)?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'u' => {
                            let hex = std::str::from_utf8(
                                self.bytes.get(self.pos..self.pos + 4)?,
                            )
                            .ok()?;
                            self.pos += 4;
                            let code = u32::from_str_radix(hex, 16).ok()?;
                            if let Some(ch) = char::from_u32(code) {
                                out.push(ch);
                            }
                        }
                        _ => return None,
                    }
                }
                _ => {
                    // Preserve multi-byte UTF-8 sequences verbatim
                    let start = self.pos - 1;
                    let remaining = std::str::from_utf8(&self.bytes[start..]).ok()?;
                    let ch = remaining.chars().next()?;
                    out.push(ch);
                    self.pos = start + ch.len_utf8();
                }
            }
        }
        None
    }

    fn parse_number(&mut self) -> Option<f64> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-') {
                self.pos += 1;
            } else {
                break;
            }
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        s.parse::<f64>().ok()
    }

    fn parse_array(&mut self) -> Option<JsonValue> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Some(JsonValue::Array(items));
        }

        loop {
            items.push(self.parse_value()?);
            self.skip_whitespace();
            match self.peek()? {
                b',' => {
                    self.pos += 1;
                }
                b']' => {
                    self.pos += 1;
                    return Some(JsonValue::Array(items));
                }
                _ => return None,
            }
        }
    }

    fn parse_object(&mut self) -> Option<JsonValue> {
        self.pos += 1; // '{'
        let mut entries = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Some(JsonValue::Object(entries));
        }

        loop {
            self.skip_whitespace();
            let key = self.parse_string()?;
            self.skip_whitespace();
            if self.peek()? != b':' {
                return None;
            }
            self.pos += 1;
            let val = self.parse_value()?;
            entries.push((key, val));
            self.skip_whitespace();
            match self.peek()? {
                b',' => {
                    self.pos += 1;
                }
                b'}' => {
                    self.pos += 1;
                    return Some(JsonValue::Object(entries));
                }
                _ => return None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boards_json_round_trip() {
        let mut board = Board::new(String::from("b1"), String::from("Roadmap \"Q1\""));
        board.pan_x = -42.5;
        board.pan_y = 18.25;
        board.zoom = 1.25;
        board.snap_to_grid = true;
        board.blocks.push(CanvasBlock {
            id: String::from("blk-1"),
            x: 100.0,
            y: 120.0,
            width: 300.0,
            height: 220.0,
            content: BlockContent::Text {
                title: String::from("Notes"),
                body: String::from("Line 1\nLine 2 with \\ and \"quotes\""),
            },
        });
        board.blocks.push(CanvasBlock {
            id: String::from("blk-2"),
            x: 450.0,
            y: 140.0,
            width: 280.0,
            height: 240.0,
            content: BlockContent::TodoList {
                title: String::from("Tasks"),
                items: vec![
                    TodoItem {
                        id: String::from("t1"),
                        text: String::from("Ship canvas"),
                        done: true,
                    },
                    TodoItem {
                        id: String::from("t2"),
                        text: String::from("Test persistence"),
                        done: false,
                    },
                ],
                draft: String::new(),
            },
        });

        board.blocks.push(CanvasBlock {
            id: String::from("blk-3"),
            x: 120.0,
            y: 420.0,
            width: 420.0,
            height: 240.0,
            content: BlockContent::Table {
                title: String::from("Milestones"),
                headers: vec![String::from("Name"), String::from("Status")],
                rows: vec![
                    vec![String::from("Alpha"), String::from("Done")],
                    vec![String::from("Beta"), String::from("In Progress")],
                ],
            },
        });
        board.blocks.push(CanvasBlock {
            id: String::from("blk-4"),
            x: 600.0,
            y: 360.0,
            width: 320.0,
            height: 180.0,
            content: BlockContent::Image {
                path: String::from("/tmp/sample.webp"),
                natural_width: 1600,
                natural_height: 900,
            },
        });
        board.connections.push(Connection {
            id: String::from("conn-1"),
            from_block_id: String::from("blk-1"),
            from_side: BlockSide::Right,
            to_block_id: String::from("blk-2"),
            to_side: BlockSide::Left,
            curvature: 0.75,
            style: ConnectionStyle::Dashed,
            has_arrow: true,
            color: [0.36, 0.61, 0.84],
        });

        let json = serialize_boards(&[board.clone()]);
        let decoded = deserialize_boards(&json).expect("valid json");
        assert_eq!(decoded, vec![board]);
    }
}
