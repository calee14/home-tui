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

use chrono::Timelike;
use sky::{CelestialBody, SkyState, SkyWidget, parse_hour_fraction};
use sprite::Sprite;
use weatherapi::WeatherResponse;

struct App {
    weather: WeatherResponse,
    day_index: usize,
    current_hour: f64,
    moon_phase: f64,
    sun_sprite: Sprite,
    moon_sprite: Sprite,
    /// User-applied offset from "now" in hours. 0 = live time.
    hour_offset: f64,
    /// User-applied offset from today in days. 0 = today.
    day_offset: i32,
}

impl App {
    fn new(weather: WeatherResponse, sun_sprite: Sprite, moon_sprite: Sprite) -> Self {
        let now = chrono::Local::now();

        App {
            weather,
            day_index: 0,
            current_hour: now.hour() as f64 + now.minute() as f64 / 60.0,
            moon_phase: 0.5,
            sun_sprite,
            moon_sprite,
            hour_offset: 0.0,
            day_offset: 0,
        }
    }

    /// Sync the viewed time from real clock + user offset.
    fn sync_time(&mut self) {
        let now = chrono::Local::now();
        let live_hour = now.hour() as f64 + now.minute() as f64 / 60.0;

        let mut total_hours = live_hour + self.hour_offset;
        let mut day = self.day_offset;

        // Wrap hours into days
        while total_hours >= 24.0 {
            total_hours -= 24.0;
            day += 1;
        }
        while total_hours < 0.0 {
            total_hours += 24.0;
            day -= 1;
        }

        // Clamp to available data range
        let max_days = self.max_days() as i32;
        day = day.clamp(0, max_days - 1);

        self.day_index = day as usize;
        self.current_hour = total_hours.clamp(0.0, 23.99);
    }

    /// Returns true if the user is viewing live (no offset applied).
    fn is_live(&self) -> bool {
        self.hour_offset == 0.0 && self.day_offset == 0
    }

    /// Reset to live time.
    fn reset_to_live(&mut self) {
        self.hour_offset = 0.0;
        self.day_offset = 0;
    }

    fn current_sky_state(&self) -> SkyState {
        let hour_idx = (self.current_hour as usize).min(23);
        let abs_i = self.day_index * 24 + hour_idx;
        let sunrise_h = parse_hour_fraction(&self.weather.daily.sunrise[self.day_index]);
        let sunset_h = parse_hour_fraction(&self.weather.daily.sunset[self.day_index]);
        let current_h = self.current_hour;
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
        let hour_idx = (self.current_hour as usize).min(23);
        let i = self.day_index * 24 + hour_idx;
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
        self.hour_offset += 1.0;
    }

    fn prev_hour(&mut self) {
        self.hour_offset -= 1.0;
    }

    fn next_day(&mut self) {
        self.day_offset += 1;
    }

    fn prev_day(&mut self) {
        self.day_offset -= 1;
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
    const REFRESH: std::time::Duration = std::time::Duration::from_secs(30);

    loop {
        // Recompute viewed time from real clock + user offset
        app.sync_time();

        terminal.draw(|frame| draw_ui(frame, &app))?;

        // Wait for a key press; if none, loop and redraw
        if event::poll(REFRESH)?
            && let Event::Key(key) = event::read()?
        {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                KeyCode::Right | KeyCode::Char('l') => app.next_hour(),
                KeyCode::Left | KeyCode::Char('h') => app.prev_hour(),
                KeyCode::Up | KeyCode::Char('k') => app.prev_day(),
                KeyCode::Down | KeyCode::Char('j') => app.next_day(),
                // Press 'n' to snap back to live/now
                KeyCode::Char('n') => app.reset_to_live(),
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

    let live_indicator = if app.is_live() {
        Span::styled(" LIVE ", Style::default().fg(Color::Green).bold())
    } else {
        Span::styled(
            format!(" {:+.0}h {:+}d ", app.hour_offset, app.day_offset),
            Style::default().fg(Color::Magenta),
        )
    };

    let info = Paragraph::new(vec![
        Line::from(vec![
            live_indicator,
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
            " ←/→ hour  ↑/↓ day  n now  q quit",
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

