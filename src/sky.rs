// src/sky.rs
use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};

use crate::sprite::Sprite;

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

