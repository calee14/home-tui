// src/sprite.rs
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
};

/// A sprite made of ASCII characters with optional per-cell foreground color.
pub struct Sprite {
    /// Each entry is (char, fg_color). Rows may differ in length.
    lines: Vec<Vec<(char, Color)>>,
    pub width: u16,
    pub height: u16,
}

impl Sprite {
    /// Build a sprite from lines of text and a single foreground color.
    /// Spaces are treated as transparent.
    pub fn from_art(art: &str, color: Color) -> Self {
        let lines: Vec<Vec<(char, Color)>> = art
            .lines()
            .map(|line| line.chars().map(|ch| (ch, color)).collect())
            .collect();
        let width = lines.iter().map(|r| r.len()).max().unwrap_or(0) as u16;
        let height = lines.len() as u16;
        Sprite {
            lines,
            width,
            height,
        }
    }

    /// Build a sprite from lines where each cell can have its own color.
    /// A callback `color_fn(ch, col, row)` decides the color per character.
    pub fn from_art_colored<F>(art: &str, color_fn: F) -> Self
    where
        F: Fn(char, usize, usize) -> Color,
    {
        let lines: Vec<Vec<(char, Color)>> = art
            .lines()
            .enumerate()
            .map(|(row, line)| {
                line.chars()
                    .enumerate()
                    .map(|(col, ch)| (ch, color_fn(ch, col, row)))
                    .collect()
            })
            .collect();
        let width = lines.iter().map(|r| r.len()).max().unwrap_or(0) as u16;
        let height = lines.len() as u16;
        Sprite {
            lines,
            width,
            height,
        }
    }

    /// Render the sprite into the buffer at absolute position (x, y),
    /// clipped to `area`. Spaces are transparent (skipped).
    pub fn render(&self, x: u16, y: u16, area: Rect, buf: &mut Buffer) {
        for (row_i, row) in self.lines.iter().enumerate() {
            let by = y + row_i as u16;
            if by < area.y || by >= area.y + area.height {
                continue;
            }
            for (col_i, &(ch, fg)) in row.iter().enumerate() {
                let bx = x + col_i as u16;
                if bx < area.x || bx >= area.x + area.width {
                    continue;
                }
                if ch == ' ' {
                    continue; // transparent
                }
                if let Some(cell) = buf.cell_mut((bx, by)) {
                    cell.set_char(ch);
                    cell.set_style(Style::default().fg(fg));
                }
            }
        }
    }
}

// ── Built-in sun & moon art ──────────────────────────────────────────

pub fn sun_sprite() -> Sprite {
    let art = r#"
       \ | /
     '-.---.-'
    -- (   ) --
     .-'---'-.
       / | \"#
        .trim_matches('\n');

    Sprite::from_art_colored(art, |ch, _col, _row| match ch {
        '\\' | '/' | '-' | '|' => Color::Rgb(255, 200, 50), // rays & outline
        '.' | '\'' | ',' | '~' => Color::Rgb(255, 220, 100), // face details
        'o' => Color::Rgb(255, 160, 20),                    // eyes
        _ => Color::Rgb(255, 200, 50),                      // default golden
    })
}

pub fn moon_sprite() -> Sprite {
    let art = r#"
       _..._      
     .'~o~~~`.
    :~~~~~o~~~:
    :~~o~~~~.~:
    `.~~~~~o~.'
      `-...-'
"#
    .trim_matches('\n');

    Sprite::from_art_colored(art, |ch, _col, _row| match ch {
        '@' => Color::Rgb(200, 200, 170),              // crater
        '.' | '\'' | '-' => Color::Rgb(220, 220, 190), // outline details
        '_' | '`' => Color::Rgb(200, 200, 180),        // edges
        _ => Color::Rgb(230, 230, 200),                // default pale
    })
}

