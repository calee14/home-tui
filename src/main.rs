// src/main.rs
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::{
    DefaultTerminal, Frame,
    layout::{Constraint, Layout},
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};

mod location;
mod sky;
mod sprite;
mod weatherapi;

use sky::{CelestialBody, SkyState, SkyWidget, parse_hour_fraction};
use sprite::Sprite;
use weatherapi::WeatherResponse;

struct App {
    weather: WeatherResponse,
    day_index: usize,
    hour_index: usize,
    moon_phase: f64,
    sun_sprite: Sprite,
    moon_sprite: Sprite,
}

impl App {
    fn new(weather: WeatherResponse, sun_sprite: Sprite, moon_sprite: Sprite) -> Self {
        let now_hour = chrono::Local::now()
            .format("%H")
            .to_string()
            .parse()
            .unwrap_or(12);
        App {
            weather,
            day_index: 0,
            hour_index: now_hour,
            moon_phase: 0.5,
            sun_sprite,
            moon_sprite,
        }
    }

    fn current_sky_state(&self) -> SkyState {
        let abs_i = self.day_index * 24 + self.hour_index;
        let sunrise_h = parse_hour_fraction(&self.weather.daily.sunrise[self.day_index]);
        let sunset_h = parse_hour_fraction(&self.weather.daily.sunset[self.day_index]);
        let current_h = self.hour_index as f64;
        let intensity =
            (self.weather.hourly.direct_normal_irradiance[abs_i] / 1000.0).clamp(0.0, 1.0);
        let condition = weather_code_to_string(self.weather.hourly.weather_code[abs_i]);

        SkyState::for_hour(
            sunrise_h,
            sunset_h,
            current_h,
            intensity,
            self.moon_phase,
            condition,
        )
    }

    fn current_info(&self) -> (f64, f64, f64, String) {
        let i = self.day_index * 24 + self.hour_index;
        (
            self.weather.hourly.temperature_2m[i],
            self.weather.hourly.relative_humidity_2m[i],
            self.weather.hourly.wind_speed_10m[i],
            self.weather.hourly.time[i].clone(),
        )
    }

    fn max_days(&self) -> usize {
        self.weather.daily.time.len()
    }

    fn next_hour(&mut self) {
        if self.hour_index < 23 {
            self.hour_index += 1;
        } else if self.day_index + 1 < self.max_days() {
            self.day_index += 1;
            self.hour_index = 0;
        }
    }

    fn prev_hour(&mut self) {
        if self.hour_index > 0 {
            self.hour_index -= 1;
        } else if self.day_index > 0 {
            self.day_index -= 1;
            self.hour_index = 23;
        }
    }

    fn next_day(&mut self) {
        if self.day_index + 1 < self.max_days() {
            self.day_index += 1;
        }
    }

    fn prev_day(&mut self) {
        if self.day_index > 0 {
            self.day_index -= 1;
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let asset_dir = find_assets_dir()?;
    let sun_path = asset_dir.join("sun.png");
    let moon_path = asset_dir.join("moon.png");

    // Let sprites render at full resolution — a 100x100 image becomes
    // 100 columns × 50 terminal rows via half-block encoding.
    // The arc positioning will keep them in bounds.
    let max_sprite_w: u16 = 13;
    let max_sprite_h: u16 = 26;
    let sun_sprite = Sprite::load(&sun_path, max_sprite_w, max_sprite_h)
        .unwrap_or_else(|e| panic!("Failed to load {}: {e}", sun_path.display()));
    let moon_sprite = Sprite::load(&moon_path, max_sprite_w, max_sprite_h)
        .unwrap_or_else(|e| panic!("Failed to load {}: {e}", moon_path.display()));

    let rt = tokio::runtime::Runtime::new()?;
    let weather = rt.block_on(async {
        let loc = location::fetch_location()
            .await
            .expect("Failed to fetch location");
        eprintln!(
            "📍 {}, {} ({:.2}, {:.2})",
            loc.city, loc.country, loc.latitude, loc.longitude
        );
        weatherapi::fetch_weather(loc.latitude, loc.longitude)
            .await
            .expect("Failed to fetch weather")
    });

    let mut terminal = ratatui::init();
    let result = run_app(&mut terminal, App::new(weather, sun_sprite, moon_sprite));
    ratatui::restore();
    result
}

fn find_assets_dir() -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let candidates = [
        std::path::PathBuf::from("assets"),
        std::path::PathBuf::from("./assets"),
        std::env::current_exe()?
            .parent()
            .unwrap_or(std::path::Path::new("."))
            .join("assets"),
    ];
    for p in &candidates {
        if p.is_dir() {
            return Ok(p.clone());
        }
    }
    Err(format!(
        "Could not find assets/ directory. Looked in: {:?}",
        candidates
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
    )
    .into())
}

fn run_app(terminal: &mut DefaultTerminal, mut app: App) -> Result<(), Box<dyn std::error::Error>> {
    loop {
        terminal.draw(|frame| draw_ui(frame, &app))?;

        if let Event::Key(key) = event::read()? {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                KeyCode::Right | KeyCode::Char('l') => app.next_hour(),
                KeyCode::Left | KeyCode::Char('h') => app.prev_hour(),
                KeyCode::Up | KeyCode::Char('k') => app.prev_day(),
                KeyCode::Down | KeyCode::Char('j') => app.next_day(),
                _ => {}
            }
        }
    }
}

fn draw_ui(frame: &mut Frame, app: &App) {
    let chunks = Layout::vertical([Constraint::Min(10), Constraint::Length(4)]).split(frame.area());

    // --- Sky ---
    let sky_state = app.current_sky_state();
    let sky_block = Block::new()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray));

    let inner = sky_block.inner(chunks[0]);
    frame.render_widget(sky_block, chunks[0]);
    frame.render_widget(
        SkyWidget {
            state: &sky_state,
            sun_sprite: &app.sun_sprite,
            moon_sprite: &app.moon_sprite,
        },
        inner,
    );

    // --- Info panel ---
    let (temp, humidity, wind, time_str) = app.current_info();
    let date = &app.weather.daily.time[app.day_index];

    let info = Paragraph::new(vec![
        Line::from(vec![
            Span::styled(
                format!(" {date} "),
                Style::default().fg(Color::White).bold(),
            ),
            Span::styled(format!("{time_str}  "), Style::default().fg(Color::Cyan)),
            Span::styled(format!("{:.1}°C  ", temp), Style::default().fg(Color::Red)),
            Span::styled(
                format!("{humidity:.0}%  "),
                Style::default().fg(Color::Cyan),
            ),
            Span::styled(
                format!("{wind:.1} km/h  "),
                Style::default().fg(Color::Green),
            ),
            Span::styled(&sky_state.condition, Style::default().fg(Color::Yellow)),
        ]),
        Line::from(Span::styled(
            " ←/→ hour  ↑/↓ day  q quit",
            Style::default().fg(Color::DarkGray),
        )),
    ])
    .block(
        Block::new()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray)),
    );
    frame.render_widget(info, chunks[1]);
}

fn weather_code_to_string(code: u32) -> String {
    match code {
        0 => "Clear",
        1 => "Mostly clear",
        2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51 | 53 | 55 => "Drizzle",
        56 | 57 => "Freezing drizzle",
        61 | 63 | 65 => "Rain",
        66 | 67 => "Freezing rain",
        71 | 73 | 75 => "Snow",
        77 => "Snow grains",
        80..=82 => "Rain showers",
        85 | 86 => "Snow showers",
        95 => "Thunderstorm",
        96 | 99 => "Thunderstorm+hail",
        _ => "Unknown",
    }
    .to_string()
}
