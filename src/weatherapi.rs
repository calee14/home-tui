use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct WeatherResponse {
    pub latitude: f64,
    pub longitude: f64,
    pub timezone: String,
    pub daily: DailyData,
    pub hourly: HourlyData,
}

#[derive(Debug, Deserialize)]
pub struct DailyData {
    pub time: Vec<String>,
    pub sunrise: Vec<String>,
    pub sunset: Vec<String>,
    pub temperature_2m_max: Vec<f64>,
    pub temperature_2m_min: Vec<f64>,
}

#[derive(Debug, Deserialize)]
pub struct HourlyData {
    pub time: Vec<String>,
    pub temperature_2m: Vec<f64>,
    pub relative_humidity_2m: Vec<f64>,
    pub wind_speed_10m: Vec<f64>,
    pub weather_code: Vec<u32>,
    pub is_day: Vec<u8>,
    pub diffuse_radiation: Vec<f64>,
    pub direct_normal_irradiance: Vec<f64>,
}

#[derive(Debug)]
pub struct HourlyWeather {
    pub time: String,
    pub temperature: f64,
    pub humidity: f64,
    pub wind_speed: f64,
    pub condition: String,
    pub sun_position: SunPosition,
    pub moon_phase: f64,
}

#[derive(Debug)]
pub enum SunPosition {
    /// Sun is up, intensity 0.0–1.0 based on radiation
    Up(f64),
    /// Sun is down
    Down,
}

impl WeatherResponse {
    pub fn get_hourly_weather(&self, daily_index: usize, moon_phase: f64) -> Vec<HourlyWeather> {
        let hours_per_day = 24;
        let start = daily_index * hours_per_day;
        let end = start + hours_per_day;

        (start..end)
            .map(|i| {
                let condition = weather_code_to_string(self.hourly.weather_code[i]);
                let sun_position = if self.hourly.is_day[i] == 1 {
                    let max_radiation = 1000.0;
                    let intensity =
                        (self.hourly.direct_normal_irradiance[i] / max_radiation).clamp(0.0, 1.0);
                    SunPosition::Up(intensity)
                } else {
                    SunPosition::Down
                };

                HourlyWeather {
                    time: self.hourly.time[i].clone(),
                    temperature: self.hourly.temperature_2m[i],
                    humidity: self.hourly.relative_humidity_2m[i],
                    wind_speed: self.hourly.wind_speed_10m[i],
                    condition,
                    sun_position,
                    moon_phase,
                }
            })
            .collect()
    }
}

fn weather_code_to_string(code: u32) -> String {
    match code {
        0 => "Clear sky",
        1 => "Mainly clear",
        2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Foggy",
        51 | 53 | 55 => "Drizzle",
        56 | 57 => "Freezing drizzle",
        61 | 63 | 65 => "Raining",
        66 | 67 => "Freezing rain",
        71 | 73 | 75 => "Snowing",
        77 => "Snow grains",
        80..=82 => "Rain showers",
        85 | 86 => "Snow showers",
        95 => "Thunderstorm",
        96 | 99 => "Thunderstorm with hail",
        _ => "Unknown",
    }
    .to_string()
}

pub async fn fetch_weather(lat: f64, lon: f64) -> Result<WeatherResponse, reqwest::Error> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?\
         latitude={lat}&longitude={lon}\
         &daily=sunrise,sunset,temperature_2m_max,temperature_2m_min\
         &hourly=temperature_2m,relative_humidity_2m,wind_speed_10m,weather_code,is_day,diffuse_radiation,direct_normal_irradiance\
         &timezone=auto"
    );

    let response = reqwest::get(&url).await?.json::<WeatherResponse>().await?;
    Ok(response)
}
