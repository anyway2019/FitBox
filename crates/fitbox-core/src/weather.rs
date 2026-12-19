//! Optional historical weather context without an API key.
//!
//! The first slice only defines an Open-Meteo archive request and parser. The
//! app can keep working offline because weather is never a required input.

use serde::Deserialize;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq)]
pub struct WeatherQuery {
    pub latitude: f64,
    pub longitude: f64,
    pub start_date: String,
    pub end_date: String,
}

impl WeatherQuery {
    pub fn url(&self) -> String {
        format!(
            "https://archive-api.open-meteo.com/v1/archive?latitude={:.5}&longitude={:.5}&start_date={}&end_date={}&hourly=temperature_2m,precipitation,wind_speed_10m,weather_code&timezone=auto",
            self.latitude, self.longitude, self.start_date, self.end_date
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WeatherPoint {
    pub time: String,
    pub temperature_c: Option<f64>,
    pub precipitation_mm: Option<f64>,
    pub wind_speed_kmh: Option<f64>,
    pub weather_code: Option<u16>,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoResponse {
    hourly: HourlyResponse,
}

#[derive(Debug, Deserialize)]
struct HourlyResponse {
    time: Vec<String>,
    temperature_2m: Vec<Option<f64>>,
    precipitation: Vec<Option<f64>>,
    wind_speed_10m: Vec<Option<f64>>,
    weather_code: Vec<Option<u16>>,
}

#[derive(Debug, Error)]
pub enum WeatherError {
    #[error("weather request failed: {0}")]
    Network(String),
    #[error("weather response is invalid: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("weather response is missing hourly data")]
    NoData,
}

pub fn parse_open_meteo_response(json: &str) -> Result<Vec<WeatherPoint>, WeatherError> {
    let response: OpenMeteoResponse = serde_json::from_str(json)?;
    let hourly = response.hourly;
    if hourly.time.is_empty() {
        return Err(WeatherError::NoData);
    }
    Ok(hourly
        .time
        .iter()
        .enumerate()
        .map(|(index, time)| WeatherPoint {
            time: time.clone(),
            temperature_c: hourly.temperature_2m.get(index).copied().flatten(),
            precipitation_mm: hourly.precipitation.get(index).copied().flatten(),
            wind_speed_kmh: hourly.wind_speed_10m.get(index).copied().flatten(),
            weather_code: hourly.weather_code.get(index).copied().flatten(),
        })
        .collect())
}

pub fn fetch_weather(query: &WeatherQuery) -> Result<Vec<WeatherPoint>, WeatherError> {
    let mut response = ureq::get(&query.url())
        .call()
        .map_err(|error| WeatherError::Network(error.to_string()))?;
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|error| WeatherError::Network(error.to_string()))?;
    parse_open_meteo_response(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_archive_url_without_api_key() {
        let query = WeatherQuery {
            latitude: 31.2304,
            longitude: 121.4737,
            start_date: "2026-12-19".to_string(),
            end_date: "2026-12-19".to_string(),
        };

        let url = query.url();

        assert!(url.starts_with("https://archive-api.open-meteo.com/v1/archive?"));
        assert!(url.contains("latitude=31.23040"));
        assert!(url.contains("temperature_2m"));
        assert!(!url.contains("api_key"));
    }

    #[test]
    fn parses_hourly_open_meteo_payload() {
        let json = r#"{
            "hourly": {
                "time": ["2026-12-19T08:00", "2026-12-19T09:00"],
                "temperature_2m": [8.4, 9.2],
                "precipitation": [0.0, 0.1],
                "wind_speed_10m": [12.0, 14.5],
                "weather_code": [3, 61]
            }
        }"#;

        let points = parse_open_meteo_response(json).expect("parse weather");

        assert_eq!(points.len(), 2);
        assert_eq!(points[1].temperature_c, Some(9.2));
        assert_eq!(points[1].weather_code, Some(61));
    }
}
