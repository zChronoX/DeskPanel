use serde::{Deserialize, Serialize};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WeatherMetrics {
    pub city: String,
    pub temp: f32,
    pub code: i32,
    pub hum: i32,
    pub wind_kmh: f32,
    pub hi: f32,
    pub lo: f32,
    pub d_wday: Vec<i32>,
    pub d_code: Vec<i32>,
    pub d_hi: Vec<i32>,
    pub d_lo: Vec<i32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CitySearchResult {
    pub name: String,
    pub admin1: String,
    pub country: String,
}

struct WeatherState {
    city: String,
    latest: Option<WeatherMetrics>,
    dirty: bool,
}

pub struct WeatherWatcher {
    pair: Arc<(Mutex<WeatherState>, Condvar)>,
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else if b == b' ' {
            out.push('+');
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

/// Calcola il giorno della settimana C (0 = Domenica .. 6 = Sabato) da una stringa ISO "YYYY-MM-DD"
fn iso_date_to_wday(iso: &str) -> i32 {
    let mut parts = iso.split('-');
    let y: i32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(2026);
    let m: i32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let d: i32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    // Algoritmo di Sakamoto (0 = Domenica .. 6 = Sabato)
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let yy = if m < 3 { y - 1 } else { y };
    let idx = (m.clamp(1, 12) - 1) as usize;
    (yy + yy / 4 - yy / 100 + yy / 400 + T[idx] + d).rem_euclid(7)
}

pub fn search_cities_open_meteo(query: &str) -> Vec<CitySearchResult> {
    let q = query.trim();
    if q.len() < 2 {
        return Vec::new();
    }
    let url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=6&language=it&format=json",
        url_encode(q)
    );
    let Ok(resp) = ureq::get(&url)
        .set("User-Agent", "DeskPanelMP157-Rust/1.0")
        .timeout(Duration::from_secs(4))
        .call()
    else {
        return Vec::new();
    };
    let Ok(val) = resp.into_json::<serde_json::Value>() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(arr) = val.get("results").and_then(|r| r.as_array()) {
        for item in arr {
            let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if name.is_empty() {
                continue;
            }
            let admin1 = item.get("admin1").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let country = item.get("country").and_then(|v| v.as_str()).unwrap_or("").to_string();
            out.push(CitySearchResult { name, admin1, country });
        }
    }
    out
}

fn fetch_weather(city: &str) -> Option<WeatherMetrics> {
    let geo_url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&language=it&format=json",
        url_encode(city)
    );
    let geo_val: serde_json::Value = ureq::get(&geo_url)
        .set("User-Agent", "DeskPanelMP157-Rust/1.0")
        .timeout(Duration::from_secs(5))
        .call()
        .ok()?
        .into_json()
        .ok()?;
    let loc = geo_val.get("results")?.as_array()?.first()?;
    let lat = loc.get("latitude")?.as_f64()?;
    let lon = loc.get("longitude")?.as_f64()?;
    let resolved_name: String = loc
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or(city)
        .chars()
        .take(32)
        .collect();

    let wx_url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=temperature_2m,relative_humidity_2m,weather_code,wind_speed_10m&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=6",
        lat, lon
    );
    let wx: serde_json::Value = ureq::get(&wx_url)
        .set("User-Agent", "DeskPanelMP157-Rust/1.0")
        .timeout(Duration::from_secs(5))
        .call()
        .ok()?
        .into_json()
        .ok()?;

    let cur = wx.get("current")?;
    let daily = wx.get("daily")?;

    let temp = cur.get("temperature_2m")?.as_f64()? as f32;
    let code = cur.get("weather_code")?.as_i64()? as i32;
    let hum = cur.get("relative_humidity_2m").and_then(|v| v.as_f64()).unwrap_or(0.0).round() as i32;
    let wind_kmh = ((cur.get("wind_speed_10m").and_then(|v| v.as_f64()).unwrap_or(0.0) * 10.0).round() / 10.0) as f32;

    let times = daily.get("time").and_then(|v| v.as_array())?;
    let codes = daily.get("weather_code").and_then(|v| v.as_array())?;
    let tmax = daily.get("temperature_2m_max").and_then(|v| v.as_array())?;
    let tmin = daily.get("temperature_2m_min").and_then(|v| v.as_array())?;

    let hi = tmax.first().and_then(|v| v.as_f64()).map(|v| v as f32).unwrap_or(temp);
    let lo = tmin.first().and_then(|v| v.as_f64()).map(|v| v as f32).unwrap_or(temp);

    let mut d_wday = Vec::new();
    let mut d_code = Vec::new();
    let mut d_hi = Vec::new();
    let mut d_lo = Vec::new();

    for idx in 1..times.len().min(6) {
        if let (Some(ts), Some(c), Some(mx), Some(mn)) = (
            times.get(idx).and_then(|v| v.as_str()),
            codes.get(idx).and_then(|v| v.as_i64()),
            tmax.get(idx).and_then(|v| v.as_f64()),
            tmin.get(idx).and_then(|v| v.as_f64()),
        ) {
            d_wday.push(iso_date_to_wday(ts));
            d_code.push(c as i32);
            d_hi.push(mx.round() as i32);
            d_lo.push(mn.round() as i32);
        }
    }

    Some(WeatherMetrics {
        city: resolved_name,
        temp: (temp * 10.0).round() / 10.0,
        code,
        hum,
        wind_kmh,
        hi: (hi * 10.0).round() / 10.0,
        lo: (lo * 10.0).round() / 10.0,
        d_wday,
        d_code,
        d_hi,
        d_lo,
    })
}

impl WeatherWatcher {
    pub fn new(initial_city: &str) -> Self {
        let pair = Arc::new((
            Mutex::new(WeatherState {
                city: initial_city.to_string(),
                latest: None,
                dirty: true,
            }),
            Condvar::new(),
        ));
        let p_clone = Arc::clone(&pair);
        thread::spawn(move || {
            loop {
                let city = {
                    let mut st = p_clone.0.lock().unwrap();
                    st.dirty = false;
                    st.city.clone()
                };
                if let Some(wx) = fetch_weather(&city) {
                    p_clone.0.lock().unwrap().latest = Some(wx);
                }
                let guard = p_clone.0.lock().unwrap();
                if !guard.dirty {
                    let _ = p_clone.1.wait_timeout(guard, Duration::from_secs(900));
                }
            }
        });
        Self { pair }
    }

    pub fn set_city(&self, city: &str) {
        let c = city.trim();
        if c.is_empty() {
            return;
        }
        let mut st = self.pair.0.lock().unwrap();
        if !st.city.eq_ignore_ascii_case(c) || st.latest.is_none() {
            st.city = c.to_string();
            st.dirty = true;
            self.pair.1.notify_all();
        }
    }

    pub fn get(&self) -> Option<WeatherMetrics> {
        self.pair.0.lock().unwrap().latest.clone()
    }
}
