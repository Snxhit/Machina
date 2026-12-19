use font8x8::{UnicodeFonts, BASIC_FONTS};

use crate::sim::element::ElementType;
use crate::sim::sim::Debug;

const CHAR_W: usize = 8;
const MENU_ROW_H: usize = 10;

pub const BRUSHES: [ElementType; 6] = [
    ElementType::Sand,
    ElementType::Water,
    ElementType::Wall,
    ElementType::Fire,
    ElementType::Oil,
    ElementType::Empty,
];

const BAR_HEIGHT: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl Rect {
    pub fn new(x: usize, y: usize, w: usize, h: usize) -> Self {
        Self { x, y, w, h }
    }

    #[inline]
    pub fn contains(self, px: usize, py: usize) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UiHit {
    ToolButton,
    Brush(ElementType),
    SizeUp,
    SizeDown,
    Pause,
    Play,
    None,
}

pub struct UiLayout {
    pub tool: Rect,
    pub size_down: Rect,
    pub size_label: Rect,
    pub size_up: Rect,
    pub pause: Rect,
    pub play: Rect,
    pub title_x: usize,
}

pub fn layout(width: usize) -> UiLayout {
    UiLayout {
        tool: Rect::new(2, 1, 64, 10),
        size_down: Rect::new(68, 1, 12, 10),
        size_label: Rect::new(82, 1, 18, 10),
        size_up: Rect::new(102, 1, 12, 10),
        pause: Rect::new(width.saturating_sub(84), 1, 40, 10),
        play: Rect::new(width.saturating_sub(42), 1, 40, 10),
        title_x: width.saturating_sub(7 * CHAR_W) / 2
    }
}

pub fn menu_rect(l: &UiLayout) -> Rect {
    Rect::new(l.tool.x, BAR_HEIGHT, l.tool.w, BRUSHES.len() * MENU_ROW_H)
}

pub fn menu_row(l: &UiLayout, i: usize) -> Option<Rect> {
    BRUSHES.get(i).map(|_| Rect::new(
        l.tool.x,
        BAR_HEIGHT + i * MENU_ROW_H,
        l.tool.w,
        MENU_ROW_H,
    ))
}

pub fn hit_test(l: &UiLayout, x: usize, y: usize, menu_open: bool) -> UiHit {
    if menu_open {
        for (i, &brush) in BRUSHES.iter().enumerate() {
            if let Some(row) = menu_row(l, i) {
                if row.contains(x, y) {
                    return UiHit::Brush(brush);
                }
            }
        }
        if menu_rect(l).contains(x, y) {
            return UiHit::ToolButton;
        }
    }

    if l.tool.contains(x, y) {
        return UiHit::ToolButton;
    }

    if l.size_down.contains(x, y) {
        return UiHit::SizeDown;
    }

    if l.size_up.contains(x, y) {
        return UiHit::SizeUp;
    }

    if l.pause.contains(x, y) {
        return UiHit::Pause;
    }

    if l.pause.contains(x, y) {
        return UiHit::Play;
    }

    UiHit::None
}

pub struct UIState {
    pub brush_color: [u8; 4],
    pub is_paused: bool,
    pub debug: Debug,
    pub selected_brush: ElementType,
    pub brush_menu_open: bool,
    pub hover: UiHit,
    pub brush_size: u32,
}

pub fn is_over_ui(y: usize, height: usize) -> bool {
    y < BAR_HEIGHT || y >= height.saturating_sub(BAR_HEIGHT)
}

pub fn render_ui(frame: &mut [u8], width: usize, height: usize, state: &UIState) {
    let l = layout(width);

    // top and bottom bar bgs
    draw_rect(frame, width, height, 0, 0, width, BAR_HEIGHT, [100, 100, 100, 100]);
    draw_rect(frame, width, height, 0, height - BAR_HEIGHT, width, BAR_HEIGHT, [100, 100, 100, 30]);

    // divider line
    draw_rect(frame, width, height, 0, BAR_HEIGHT - 1, width, 1, [200, 200, 200, 100]);
    draw_rect(frame, width, height, 0,  height - BAR_HEIGHT, width, 1, [200, 200, 200, 100]);

    // tool dropdown button
    draw_button(frame, width, height, l.tool, state.brush_color, state.hover == UiHit::ToolButton, state.brush_menu_open);
    draw_text(frame, width, height, l.tool.x + 8, l.tool.y + 1, state.selected_brush.label(), [240, 240, 240, 255]);
    draw_text(frame, width, height, l.tool.x + l.tool.w - 8, l.tool.y + 1, "v", [200, 200, 200, 255]);

    // size controls and label
    draw_button(frame, width, height, l.size_down, [0, 0, 0, 0], state.hover == UiHit::SizeDown, false);
    draw_centered_text(frame, width, height, l.size_down, "-", [240, 240, 240, 255]);

    draw_centered_text(frame, width, height, l.size_label, &format!("{:02}", state.brush_size), [230, 230, 230, 255]);

    draw_button(frame, width, height, l.size_up, [0, 0, 0, 0], state.hover == UiHit::SizeUp, false);
    draw_centered_text(frame, width, height, l.size_up, "+", [240, 240, 240, 255]);

    // heading at top
    draw_text(frame, width, height, l.title_x, 2, "Machina", [220, 220, 220, 255]);

    // time control buttons
    draw_button(frame, width, height, l.pause, [200, 200, 200, 255], state.hover == UiHit::Pause, state.is_paused);
    draw_centered_text(frame, width, height, l.pause, "PAUSE", [240, 240, 240, 255]);

    draw_button(frame, width, height, l.play, [80, 200, 120, 255], state.hover == UiHit::Play, !state.is_paused);
    draw_centered_text(frame, width, height, l.play, "PLAY", [240, 240, 240, 255]);

    // debug at bottom
    let debug_text = format!("TIME: {:.2} | FPS: {:.2}", state.debug.elapsed_secs, state.debug.fps); 
    draw_text(frame, width, height, 4, height - BAR_HEIGHT + 3, &debug_text, [200, 200, 200, 155]);

    // the dropdown menu itslef
    if state.brush_menu_open {
        let menu = menu_rect(&l);
        draw_rect(frame, width, height, menu.x, menu.y, menu.w, menu.h, [35, 35, 40, 255]);

        for (i, &brush) in BRUSHES.iter().enumerate() {
            let Some(row) = menu_row(&l, i) else {
                continue;
            };

            if state.hover == UiHit::Brush(brush) {
                draw_rect(frame, width, height, row.x + 1, row.y, row.w - 2, row.h, [80, 80, 95, 255]);
            }

            draw_rect(frame, width, height, row.x + 3, row.y + 3, 4, 4, brush.color());
            draw_text(frame, width, height, row.x + 10, row.y + 1, brush.label(), [240, 240, 240, 255]);

            if brush == state.selected_brush {
                draw_text(frame, width, height, row.x + row.w - 8, row.y + 1, "*", [255, 220, 80, 255]);
            }
        }
    }
}

// drawing helpers
fn draw_button(frame: &mut [u8], width: usize, height: usize, r: Rect, accent: [u8; 4], hovered: bool, active: bool) {
    let bg = if active {
        [90, 90, 110, 255]
    } else if hovered {
        [85, 85, 85, 255]
    } else {
        [55, 55, 55, 255]
    };

    draw_rect(frame, width, height, r.x, r.y, r.w, r.h, bg);
    draw_rect(frame, width, height, r.x, r.y, r.w, 1, [210, 210, 210, 255]);
    draw_rect(frame, width, height, r.x, r.y + r.h - 1, r.w, 1, [30, 30, 30, 255]);

    if accent[3] != 0 {
        draw_rect(frame, width, height, r.x + 2, r.y + 3, 4, 4, accent);
    }
}

fn draw_pause_icon(frame: &mut [u8], width: usize, height: usize, r: Rect, color: [u8; 4]) {
    let x0 = r.x + r.w / 2 - 3;
    let y0 = r.y + 3;
    for y in y0..(y0 + 5) {
        set_pixel(frame, width, height, x0, y, color);
        set_pixel(frame, width, height, x0 + 1, y, color);
        set_pixel(frame, width, height, x0 + 4, y, color);
        set_pixel(frame, width, height, x0 + 5, y, color);
    }
}

fn draw_play_icon(frame: &mut [u8], width: usize, height: usize, r: Rect, color: [u8; 4]) {
    let x0 = r.x + r.w / 2 - 2;
    let y0 = r.y + 3;
    for row in 0..5usize {
        let cols = match row {
            0 | 4 => 1,
            1 | 3 => 3,
            _ => 4,
        };
        for col in 0..cols {
            set_pixel(frame, width, height, x0 + col, y0 + row, color);
        }
    }
}

#[inline(always)]
fn set_pixel(frame: &mut [u8], width: usize, height: usize, x: usize, y: usize, color: [u8; 4]) {
    if x >= width || y >= height {
        return;
    }

    let alpha = color[3] as u16;
    if alpha == 0 {
        return;
    }

    let idx = (y * width + x) * 4;

    if alpha == 255 {
        frame[idx..idx + 4].copy_from_slice(&color);
        return;
    }

    let inv_alpha = 255 - alpha;
    frame[idx] = ((color[0] as u16 * alpha + frame[idx] as u16 * inv_alpha) / 255) as u8;
    frame[idx + 1] = ((color[1] as u16 * alpha + frame[idx + 1] as u16 * inv_alpha) / 255) as u8;
    frame[idx + 2] = ((color[2] as u16 * alpha + frame[idx + 2] as u16 * inv_alpha) / 255) as u8;
    frame[idx + 3] = 255;
}

fn draw_rect(frame: &mut [u8], width: usize, height: usize, rx: usize, ry: usize, rw: usize, rh: usize, color: [u8; 4]) {
    for y in ry..(ry + rh) {
        for x in rx..(rx + rw) {
            set_pixel(frame, width, height, x, y, color);
        }
    }
}

fn draw_text(frame: &mut [u8], width: usize, height: usize, x: usize, y: usize, text: &str, color: [u8; 4]) {
    let mut cursor_x = x;
    for ch in text.chars() {
        if let Some(glyph) = BASIC_FONTS.get(ch) {
            for (row_idx, &row_bits) in glyph.iter().enumerate() {
                for col_idx in 0..8 {
                    if (row_bits >> col_idx) & 1 == 1 {
                        set_pixel(frame, width, height, cursor_x + col_idx, y + row_idx, color);
                    }
                }
            }
        }
        cursor_x += 8;
    }
}

fn draw_centered_text(frame: &mut [u8], width: usize, height: usize, r: Rect, text: &str, color: [u8; 4]) {
    let tw = text.chars().count() * CHAR_W;
    let x = r.x + r.w.saturating_sub(tw) / 2;
    draw_text(frame, width, height, x, r.y, text, color);
}