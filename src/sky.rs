// src/sky.rs
use crate::sprite::Sprite;
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
    widgets::Widget,
};

// ── Rain ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RainDirection {
    Straight, // |
    Left,     // /  (falls to the left)
    Right,    // \  (falls to the right)
}

impl RainDirection {
    pub fn char(&self) -> char {
        match self {
            RainDirection::Straight => '|',
            RainDirection::Left => '/',
            RainDirection::Right => '\\',
        }
    }

    pub fn delta(&self) -> (i32, i32) {
        match self {
            RainDirection::Straight => (0, 1),
            RainDirection::Left => (-1, 1),
            RainDirection::Right => (1, 1),
        }
    }
}

#[derive(Debug, Clone)]
struct Raindrop {
    x: i32,
    y: i32,
    /// Per-drop speed multiplier (e.g. 0.5 = half speed, 2.0 = double speed).
    speed: f64,
    /// Accumulated fractional movement for this drop.
    move_acc: f64,
}

#[derive(Debug, Clone)]
pub struct RainState {
    drops: Vec<Raindrop>,
    direction: RainDirection,
    pub width: u16,
    pub height: u16,
    spawn_accumulator: f64,
    pub spawn_interval: f64,
    pub move_interval: f64,
    pub spawn_density: u16,
    pub rain_color: Color,
    /// Minimum per-drop speed multiplier (default 0.5).
    pub speed_min: f64,
    /// Maximum per-drop speed multiplier (default 1.5).
    pub speed_max: f64,
}

impl RainState {
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            drops: Vec::new(),
            direction: RainDirection::Straight,
            width,
            height,
            spawn_accumulator: 0.0,
            spawn_interval: 2.0,
            move_interval: 1.0,
            spawn_density: 8,
            rain_color: Color::Cyan,
            speed_min: 0.5,
            speed_max: 1.5,
        }
    }

    pub fn set_direction(&mut self, dir: RainDirection) {
        self.direction = dir;
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        self.width = width;
        self.height = height;
        self.drops
            .retain(|d| d.x >= 0 && d.x < width as i32 && d.y < height as i32);
    }

    /// Generate a random speed multiplier in [speed_min, speed_max].
    fn rand_speed(&self) -> f64 {
        // Map a random u32 to a f64 in the [min, max] range.
        let t = (fastrand::u32(..) as f64) / (u32::MAX as f64);
        self.speed_min + t * (self.speed_max - self.speed_min)
    }

    /// Advance the simulation by `dt` ticks (typically 1.0 per frame tick).
    pub fn update(&mut self, dt: f64) {
        if self.width == 0 || self.height == 0 {
            return;
        }

        // ── Spawn ───────────────────────────────────────────────
        self.spawn_accumulator += dt;
        while self.spawn_accumulator >= self.spawn_interval {
            self.spawn_accumulator -= self.spawn_interval;
            self.spawn_drops();
        }

        // ── Move (per-drop speed) ───────────────────────────────
        let (dx, dy) = self.direction.delta();
        let w = self.width as i32;
        let h = self.height as i32;

        for drop in &mut self.drops {
            drop.move_acc += dt * drop.speed;
            while drop.move_acc >= self.move_interval {
                drop.move_acc -= self.move_interval;
                drop.x += dx;
                drop.y += dy;
            }
        }

        self.drops
            .retain(|d| d.x >= 0 && d.x < w && d.y >= 0 && d.y < h);
    }

    fn spawn_drops(&mut self) {
        for _ in 0..self.spawn_density {
            let x = fastrand::i32(0..self.width as i32);
            self.drops.push(Raindrop {
                x,
                y: 0,
                speed: self.rand_speed(),
                move_acc: 0.0,
            });
        }
    }

    pub fn clear(&mut self) {
        self.drops.clear();
        self.spawn_accumulator = 0.0;
    }

    /// Build a RainState pre-configured for a weather condition string.
    /// Returns None if the condition isn't rainy.
    pub fn from_condition(condition: &str) -> Option<Self> {
        let cond = condition.to_lowercase();
        let is_rainy = cond.contains("rain")
            || cond.contains("drizzle")
            || cond.contains("thunder")
            || cond.contains("shower");
        if !is_rainy {
            return None;
        }

        let mut rain = RainState::new(0, 0); // resized on first render

        if cond.contains("thunder") || cond.contains("heavy") {
            rain.spawn_density = 8;
            rain.spawn_interval = 1.0;
            rain.move_interval = 1.0;
            rain.rain_color = Color::LightBlue;
            rain.set_direction(RainDirection::Right);
            rain.speed_min = 0.8;
            rain.speed_max = 2.0;
        } else if cond.contains("drizzle") || cond.contains("light") {
            rain.spawn_density = 2;
            rain.spawn_interval = 2.0;
            rain.move_interval = 2.0;
            rain.rain_color = Color::DarkGray;
            rain.set_direction(RainDirection::Straight);
            rain.speed_min = 0.4;
            rain.speed_max = 1.0;
        } else {
            // normal rain
            rain.spawn_density = 5;
            rain.spawn_interval = 3.0;
            rain.move_interval = 1.0;
            rain.rain_color = Color::Cyan;
            rain.set_direction(RainDirection::Straight);
            rain.speed_min = 0.5;
            rain.speed_max = 1.5;
        }

        Some(rain)
    }

    /// Render all drops onto the buffer within the given area.
    pub fn render_onto(&self, area: Rect, buf: &mut Buffer) {
        let ch = self.direction.char();
        let style = Style::default().fg(self.rain_color);

        for drop in &self.drops {
            let sx = area.x as i32 + drop.x;
            let sy = area.y as i32 + drop.y;

            if sx >= area.left() as i32
                && sx < area.right() as i32
                && sy >= area.top() as i32
                && sy < area.bottom() as i32
            {
                let cell = &mut buf[(sx as u16, sy as u16)];
                cell.set_char(ch);
                cell.set_style(style);
            }
        }
    }
}

// ── Sky ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct SkyState {
    pub body: CelestialBody,
    pub progress: f64,
    pub condition: String,
}

#[derive(Debug, Clone)]
pub enum CelestialBody {
    Sun { intensity: f64 },
    Moon { phase: f64 },
}

impl SkyState {
    pub fn for_hour(
        sunrise_hour: f64,
        sunset_hour: f64,
        current_hour: f64,
        sun_intensity: f64,
        moon_phase: f64,
        condition: String,
    ) -> Self {
        let is_day = current_hour >= sunrise_hour && current_hour < sunset_hour;
        if is_day {
            let day_length = sunset_hour - sunrise_hour;
            let progress = if day_length > 0.0 {
                ((current_hour - sunrise_hour) / day_length).clamp(0.0, 1.0)
            } else {
                0.5
            };
            SkyState {
                body: CelestialBody::Sun {
                    intensity: sun_intensity,
                },
                progress,
                condition,
            }
        } else {
            let night_length = (24.0 - sunset_hour) + sunrise_hour;
            let hours_since_sunset = if current_hour >= sunset_hour {
                current_hour - sunset_hour
            } else {
                (24.0 - sunset_hour) + current_hour
            };
            let progress = if night_length > 0.0 {
                (hours_since_sunset / night_length).clamp(0.0, 1.0)
            } else {
                0.5
            };
            SkyState {
                body: CelestialBody::Moon { phase: moon_phase },
                progress,
                condition,
            }
        }
    }

    fn arc_position(&self, area: Rect, sprite_w: u16, sprite_h: u16) -> (u16, u16) {
        let w = area.width.saturating_sub(sprite_w) as f64;
        let h = area.height.saturating_sub(sprite_h) as f64;
        let angle = std::f64::consts::PI * (1.0 - self.progress);
        let x = (w * self.progress) as u16;
        let y = (h * (1.0 - angle.sin() * 0.85)) as u16;
        (x, y)
    }
}

pub struct SkyWidget<'a> {
    pub state: &'a SkyState,
    pub sun_sprite: &'a Sprite,
    pub moon_sprite: &'a Sprite,
    pub rain: Option<&'a RainState>,
}

impl<'a> Widget for SkyWidget<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width < 10 || area.height < 5 {
            return;
        }

        let sprite = match &self.state.body {
            CelestialBody::Sun { .. } => self.sun_sprite,
            CelestialBody::Moon { .. } => self.moon_sprite,
        };
        let (ax, ay) = self.state.arc_position(area, sprite.width, sprite.height);
        sprite.render(area.x + ax, area.y + ay, area, buf);

        // Render rain on top of everything
        if let Some(rain) = self.rain {
            rain.render_onto(area, buf);
        }
    }
}

pub fn parse_hour_fraction(datetime_str: &str) -> f64 {
    if let Some(time_part) = datetime_str.split('T').nth(1) {
        let parts: Vec<&str> = time_part.split(':').collect();
        if parts.len() >= 2 {
            let h: f64 = parts[0].parse().unwrap_or(0.0);
            let m: f64 = parts[1].parse().unwrap_or(0.0);
            return h + m / 60.0;
        }
    }
    12.0
}

