// src/sprite.rs
use image::{DynamicImage, GenericImageView, imageops::FilterType};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
};
use std::path::Path;
pub struct Sprite {
    pixels: Vec<Vec<[u8; 4]>>,
    pub width: u16,
    pub height: u16,
}
impl Sprite {
    /// Load a PNG and fit to max_w columns × max_h terminal rows.
    /// Uses nearest-neighbor to preserve pixel art.
    pub fn load<P: AsRef<Path>>(
        path: P,
        max_w: u16,
        max_h: u16,
    ) -> Result<Self, image::ImageError> {
        let img = image::open(path)?;
        let resized = fit_image(&img, max_w as u32, max_h as u32 * 2);
        let (pw, ph) = resized.dimensions();
        let mut pixels: Vec<Vec<[u8; 4]>> = Vec::with_capacity(ph as usize);
        for y in 0..ph {
            let mut row = Vec::with_capacity(pw as usize);
            for x in 0..pw {
                let p = resized.get_pixel(x, y);
                row.push([p[0], p[1], p[2], p[3]]);
            }
            pixels.push(row);
        }
        if pixels.len() % 2 != 0 {
            pixels.push(vec![[0, 0, 0, 0]; pw as usize]);
        }
        Ok(Sprite {
            width: pw as u16,
            height: (pixels.len() / 2) as u16,
            pixels,
        })
    }
    pub fn render(&self, x: u16, y: u16, area: Rect, buf: &mut Buffer) {
        for cy in 0..self.height {
            let top_row = (cy as usize) * 2;
            let bot_row = top_row + 1;
            for cx in 0..self.width {
                let bx = x + cx;
                let by = y + cy;
                if bx < area.x
                    || bx >= area.x + area.width
                    || by < area.y
                    || by >= area.y + area.height
                {
                    continue;
                }
                let top = &self.pixels[top_row][cx as usize];
                let bot = if bot_row < self.pixels.len() {
                    &self.pixels[bot_row][cx as usize]
                } else {
                    &[0, 0, 0, 0]
                };
                let top_vis = top[3] >= 128;
                let bot_vis = bot[3] >= 128;
                if !top_vis && !bot_vis {
                    continue;
                }
                if let Some(cell) = buf.cell_mut((bx, by)) {
                    if top_vis && bot_vis {
                        cell.set_char('▀');
                        cell.set_style(
                            Style::default()
                                .fg(Color::Rgb(top[0], top[1], top[2]))
                                .bg(Color::Rgb(bot[0], bot[1], bot[2])),
                        );
                    } else if top_vis {
                        cell.set_char('▀');
                        cell.set_style(Style::default().fg(Color::Rgb(top[0], top[1], top[2])));
                    } else {
                        cell.set_char('▄');
                        cell.set_style(Style::default().fg(Color::Rgb(bot[0], bot[1], bot[2])));
                    }
                }
            }
        }
    }
}
fn fit_image(img: &DynamicImage, max_w: u32, max_h: u32) -> DynamicImage {
    let (ow, oh) = img.dimensions();
    let scale = (max_w as f64 / ow as f64)
        .min(max_h as f64 / oh as f64)
        .min(1.0); // never upscale
    if scale >= 1.0 {
        return img.clone(); // already fits, no resize needed
    }
    let nw = ((ow as f64 * scale) as u32).max(1);
    let nh = ((oh as f64 * scale) as u32).max(1);
    img.resize_exact(nw, nh, FilterType::Nearest)
}

