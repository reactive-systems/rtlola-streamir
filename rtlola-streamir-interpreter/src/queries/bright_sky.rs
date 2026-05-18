use reqwest::Url;
use rtlola_io_plugins::value::Value;
use rtlola_streamir::ir::{FloatTy, Type};
use serde::{Deserialize, Serialize};
use threadpool::ThreadPool;

use crate::queries::{OpenDatabaseError, PrepareQueryError, PrepareQuerySuccess, QueryInterface};

pub struct BrightSky {
    url: Url,
    thread_pool: ThreadPool,
}

impl QueryInterface for BrightSky {
    fn new(database_path: String) -> Result<Self, OpenDatabaseError> {
        Ok(Self {
            url: Url::parse(&database_path).map_err(|_| OpenDatabaseError::UnsupportedDatabase)?,
            thread_pool: ThreadPool::new(8),
        })
    }

    fn prepare_query(
        &mut self,
        _query_id: usize,
        query: &str,
        placeholder_ty: Vec<Type>,
        target_ty: Vec<Type>,
    ) -> Result<PrepareQuerySuccess, PrepareQueryError> {
        if query != "" {
            return Err(PrepareQueryError::UnsupportedQuery(None));
        }
        if placeholder_ty != vec![Type::Float(FloatTy::Float64); 2] {
            return Err(PrepareQueryError::WrongPlaceholderTy);
        }
        if target_ty != vec![Type::Float(FloatTy::Float64)] {
            return Err(PrepareQueryError::WrongTargetTy);
        }
        Ok(PrepareQuerySuccess::Unsafe)
    }

    fn accept_query(
        &mut self,
        _query_id: usize,
        placeholders: Vec<Value>,
        result_queue: super::QueryResultSender,
        status_signal: super::StatusSignal,
    ) {
        let mut url = self.url.clone();
        self.thread_pool.execute(move || {
            let [lat, lon] = placeholders.try_into().unwrap();
            let lat: f64 = lat.try_into().unwrap();
            let lon: f64 = lon.try_into().unwrap();
            url.query_pairs_mut()
                .append_pair("lat", &lat.to_string())
                .append_pair("lon", &lon.to_string());
            let Ok(response) = reqwest::blocking::get(url) else {
                status_signal.error();
                return;
            };
            let Ok(WeatherResponse {
                weather,
                sources: _,
            }) = response.json()
            else {
                status_signal.error();
                return;
            };
            let Some(temperature) = weather.temperature else {
                status_signal.error();
                return;
            };
            result_queue
                .send(vec![Value::Float(temperature.try_into().unwrap())])
                .unwrap();
            status_signal.finished_successfully();
        });
    }

    fn finish(&mut self) {
        self.thread_pool.join();
    }
}

/// Top-level response from the Bright Sky current weather endpoint.
/// Documentation taken from: https://brightsky.dev/docs/#/operations/getCurrentWeather
#[derive(Debug, Deserialize, Serialize)]
pub struct WeatherResponse {
    /// The current weather record for the requested location.
    pub weather: CurrentWeatherRecord,
    /// List of sources used to construct the weather record.
    pub sources: Vec<Source>,
}

/// Current weather observations at a specific point in time.
#[derive(Debug, Deserialize, Serialize)]
pub struct CurrentWeatherRecord {
    /// ISO 8601-formatted timestamp of this weather record.
    pub timestamp: String,

    /// Bright Sky source ID for this record.
    pub source_id: i64,

    /// Total cloud cover at timestamp, in percent.
    pub cloud_cover: Option<f64>,

    /// Current weather conditions.
    ///
    /// Unlike numerical parameters, this field is not taken directly from raw
    /// data but is calculated from multiple raw fields as a best effort.
    /// Not all values are available for all source types.
    pub condition: Option<Condition>,

    /// Dew point at timestamp, 2 m above ground, in °C.
    pub dew_point: Option<f64>,

    /// Icon alias suitable for the current weather conditions.
    ///
    /// Unlike numerical parameters, this field is not taken directly from raw
    /// data but is calculated from multiple raw fields as a best effort.
    /// Not all values are available for all source types.
    pub icon: Option<Icon>,

    /// Atmospheric pressure at timestamp, reduced to mean sea level, in hPa.
    pub pressure_msl: Option<f64>,

    /// Relative humidity at timestamp, in percent.
    pub relative_humidity: Option<f64>,

    /// Air temperature at timestamp, 2 m above the ground, in °C.
    pub temperature: Option<f64>,

    /// Visibility at timestamp, in meters.
    pub visibility: Option<f64>,

    /// Total precipitation during the previous 10 minutes, in mm.
    pub precipitation_10: Option<f64>,

    /// Total precipitation during the previous 30 minutes, in mm.
    pub precipitation_30: Option<f64>,

    /// Total precipitation during the previous 60 minutes, in mm.
    pub precipitation_60: Option<f64>,

    /// Solar irradiation during the previous 10 minutes, in kWh/m².
    pub solar_10: Option<f64>,

    /// Solar irradiation during the previous 30 minutes, in kWh/m².
    pub solar_30: Option<f64>,

    /// Solar irradiation during the previous 60 minutes, in kWh/m².
    pub solar_60: Option<f64>,

    /// Sunshine duration during the previous 30 minutes, in seconds.
    pub sunshine_30: Option<f64>,

    /// Sunshine duration during the previous 60 minutes, in seconds.
    pub sunshine_60: Option<f64>,

    /// Mean wind direction during the previous 10 minutes, 10 m above the
    /// ground, in degrees (0–360).
    pub wind_direction_10: Option<f64>,

    /// Mean wind direction during the previous 30 minutes, 10 m above the
    /// ground, in degrees (0–360).
    pub wind_direction_30: Option<f64>,

    /// Mean wind direction during the previous 60 minutes, 10 m above the
    /// ground, in degrees (0–360).
    pub wind_direction_60: Option<f64>,

    /// Mean wind speed during the previous 10 minutes, 10 m above the ground,
    /// in km/h.
    pub wind_speed_10: Option<f64>,

    /// Mean wind speed during the previous 30 minutes, 10 m above the ground,
    /// in km/h.
    pub wind_speed_30: Option<f64>,

    /// Mean wind speed during the previous 60 minutes, 10 m above the ground,
    /// in km/h.
    pub wind_speed_60: Option<f64>,

    /// Direction of the maximum wind gust during the previous 10 minutes,
    /// 10 m above the ground, in degrees (0–360).
    pub wind_gust_direction_10: Option<f64>,

    /// Direction of the maximum wind gust during the previous 30 minutes,
    /// 10 m above the ground, in degrees (0–360).
    pub wind_gust_direction_30: Option<f64>,

    /// Direction of the maximum wind gust during the previous 60 minutes,
    /// 10 m above the ground, in degrees (0–360).
    pub wind_gust_direction_60: Option<f64>,

    /// Speed of the maximum wind gust during the previous 10 minutes,
    /// 10 m above the ground, in km/h.
    pub wind_gust_speed_10: Option<f64>,

    /// Speed of the maximum wind gust during the previous 30 minutes,
    /// 10 m above the ground, in km/h.
    pub wind_gust_speed_30: Option<f64>,

    /// Speed of the maximum wind gust during the previous 60 minutes,
    /// 10 m above the ground, in km/h.
    pub wind_gust_speed_60: Option<f64>,
}

/// Describes current weather conditions as a discrete category.
///
/// Calculated from multiple raw data fields as a best effort; not all values
/// are available for all source types.
#[derive(Debug, Deserialize, Serialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Condition {
    /// No precipitation, no significant weather phenomena.
    Dry,
    /// Fog reducing visibility.
    Fog,
    /// Liquid precipitation.
    Rain,
    /// Mixed rain and snow.
    Sleet,
    /// Solid precipitation in the form of snowflakes.
    Snow,
    /// Solid precipitation in the form of ice pellets.
    Hail,
    /// Thunderstorm activity present.
    Thunderstorm,
}

/// Icon alias suitable for display alongside current weather conditions.
///
/// Calculated from multiple raw data fields as a best effort; not all values
/// are available for all source types.
#[derive(Debug, Deserialize, Serialize, Clone, Copy)]
#[serde(rename_all = "kebab-case")]
pub enum Icon {
    /// Clear sky during the day.
    ClearDay,
    /// Clear sky at night.
    ClearNight,
    /// Partial cloud cover during the day.
    PartlyCloudyDay,
    /// Partial cloud cover at night.
    PartlyCloudyNight,
    /// Overcast sky.
    Cloudy,
    /// Foggy conditions.
    Fog,
    /// Windy conditions.
    Wind,
    /// Rainy conditions.
    Rain,
    /// Sleet conditions.
    Sleet,
    /// Snowy conditions.
    Snow,
    /// Hail conditions.
    Hail,
    /// Thunderstorm conditions.
    Thunderstorm,
}

/// A Bright Sky data source used to construct a weather record.
#[derive(Debug, Deserialize, Serialize)]
pub struct Source {
    /// Bright Sky source ID.
    pub id: i64,

    /// DWD weather station ID.
    pub dwd_station_id: Option<String>,

    /// WMO weather station ID.
    pub wmo_station_id: Option<String>,

    /// DWD weather station name.
    pub station_name: Option<String>,

    /// The type of observations provided by this source.
    pub observation_type: ObservationType,

    /// Timestamp of the first available record for this source (ISO 8601).
    pub first_record: String,

    /// Timestamp of the latest available record for this source (ISO 8601).
    pub last_record: String,

    /// Station latitude in decimal degrees.
    pub lat: f64,

    /// Station longitude in decimal degrees.
    pub lon: f64,

    /// Station height in meters above sea level.
    pub height: f64,

    /// Distance of the weather station from the requested coordinates, in
    /// meters. Only present when `lat`/`lon` query parameters were provided.
    pub distance: Option<f64>,
}

/// Classifies the observation method of a [`Source`].
#[derive(Debug, Deserialize, Serialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum ObservationType {
    /// Archived past observations.
    Historical,
    /// Near-real-time observations.
    Current,
    /// SYNOP surface observations.
    Synop,
    /// Model-based forecast data.
    Forecast,
}
