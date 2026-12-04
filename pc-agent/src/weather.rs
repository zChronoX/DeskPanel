use serde::{Deserialize, Serialize};
use crate::supervise::{spawn_supervised, LockExt};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct WeatherHour {
    pub hour: i32,
    pub temp: i32,
    pub code: i32,
    #[serde(default)]
    pub night: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WeatherMetrics {
    pub city: String,
    pub temp: f32,
    #[serde(default)]
    pub feels: f32,
    pub code: i32,
    #[serde(default)]
    pub is_night: bool,
    pub hum: i32,
    pub wind_kmh: f32,
    #[serde(default)]
    pub wind_dir: String,
    #[serde(default)]
    pub precip_pct: i32,
    #[serde(default)]
    pub sunrise: String,
    #[serde(default)]
    pub sunset: String,
    pub hi: f32,
    pub lo: f32,
    #[serde(default)]
    pub hourly: Vec<WeatherHour>,
    pub d_wday: Vec<i32>,
    pub d_code: Vec<i32>,
    pub d_hi: Vec<i32>,
    pub d_lo: Vec<i32>,
    #[serde(default)]
    pub d_pop: Vec<i32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CitySearchResult {
    pub name: String,
    pub admin1: String,
    pub country: String,
    #[serde(default)]
    pub latitude: f64,
    #[serde(default)]
    pub longitude: f64,
}

/// Localita' del meteo: con le coordinate le previsioni non dipendono piu' dal nome
/// (niente omonimi). Senza coordinate (configurazione vecchia o comando "set_city" dalla board)
/// si cerca il nome e si usa il primo risultato.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WeatherLocation {
    pub name: String,
    pub coords: Option<(f64, f64)>,
}

struct WeatherState {
    loc: WeatherLocation,
    latest: Option<WeatherMetrics>,
    /// Localita' trovata cercando il nome: l'agent la salva nella configurazione
    resolved: Option<CitySearchResult>,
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

fn deg_to_cardinal(deg: f64) -> &'static str {
    const DIRS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SO", "O", "NO"];
    let norm = deg.rem_euclid(360.0);
    let idx = ((norm + 22.5) / 45.0).floor() as usize % 8;
    DIRS[idx]
}

/// Estrae "HH:MM" da "2026-12-03T07:31"
fn extract_hhmm(iso: &str) -> String {
    iso.split('T')
        .nth(1)
        .map(|t| t.chars().take(5).collect())
        .unwrap_or_default()
}

/// Estrae l'ora (0..23) da "2026-12-03T14:00"
fn extract_hour(iso: &str) -> i32 {
    iso.split('T')
        .nth(1)
        .and_then(|t| t.get(..2))
        .and_then(|h| h.parse::<i32>().ok())
        .unwrap_or(0)
        .clamp(0, 23)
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
            let (Some(latitude), Some(longitude)) = (
                item.get("latitude").and_then(|v| v.as_f64()),
                item.get("longitude").and_then(|v| v.as_f64()),
            ) else {
                continue;
            };
            out.push(CitySearchResult { name, admin1, country, latitude, longitude });
        }
    }
    out
}

fn http_json(url: &str) -> Option<serde_json::Value> {
    ureq::get(url)
        .set("User-Agent", "DeskPanelMP157-Rust/1.0")
        .timeout(Duration::from_secs(5))
        .call()
        .ok()?
        .into_json()
        .ok()
}

/// Primo risultato della ricerca per nome (solo per localita' senza coordinate)
fn geocode_first(name: &str) -> Option<CitySearchResult> {
    search_cities_open_meteo(name).into_iter().next()
}

pub fn forecast_url(lat: f64, lon: f64) -> String {
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.4}&longitude={:.4}&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m,wind_direction_10m,is_day&hourly=temperature_2m,weather_code,precipitation_probability,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,sunrise,sunset&timezone=auto&forecast_days=6",
        lat, lon
    )
}

/// Converte la risposta di Open-Meteo nel blocco meteo del protocollo
pub fn parse_forecast(city: &str, wx: &serde_json::Value) -> Option<WeatherMetrics> {
    let resolved_name: String = city.chars().take(32).collect();
    let cur = wx.get("current")?;
    let daily = wx.get("daily")?;

    let temp = cur.get("temperature_2m")?.as_f64()? as f32;
    let feels = cur
        .get("apparent_temperature")
        .and_then(|v| v.as_f64())
        .unwrap_or(temp as f64) as f32;
    let code = cur.get("weather_code")?.as_i64()? as i32;
    let is_night = cur.get("is_day").and_then(|v| v.as_i64()).unwrap_or(1) == 0;
    let hum = cur.get("relative_humidity_2m").and_then(|v| v.as_f64()).unwrap_or(0.0).round() as i32;
    let wind_kmh = ((cur.get("wind_speed_10m").and_then(|v| v.as_f64()).unwrap_or(0.0) * 10.0).round() / 10.0) as f32;
    let wind_dir = cur
        .get("wind_direction_10m")
        .and_then(|v| v.as_f64())
        .map(deg_to_cardinal)
        .unwrap_or("")
        .to_string();

    let times = daily.get("time").and_then(|v| v.as_array())?;
    let codes = daily.get("weather_code").and_then(|v| v.as_array())?;
    let tmax = daily.get("temperature_2m_max").and_then(|v| v.as_array())?;
    let tmin = daily.get("temperature_2m_min").and_then(|v| v.as_array())?;
    let dpop = daily.get("precipitation_probability_max").and_then(|v| v.as_array());
    let sunrise = daily
        .get("sunrise")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .and_then(|v| v.as_str())
        .map(extract_hhmm)
        .unwrap_or_default();
    let sunset = daily
        .get("sunset")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .and_then(|v| v.as_str())
        .map(extract_hhmm)
        .unwrap_or_default();

    let hi = tmax.first().and_then(|v| v.as_f64()).map(|v| v as f32).unwrap_or(temp);
    let lo = tmin.first().and_then(|v| v.as_f64()).map(|v| v as f32).unwrap_or(temp);

    let mut precip_pct = dpop
        .and_then(|a| a.first())
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
        .round()
        .clamp(0.0, 100.0) as i32;

    let mut hourly = Vec::new();
    if let Some(hobj) = wx.get("hourly") {
        let h_times = hobj.get("time").and_then(|v| v.as_array());
        let h_temps = hobj.get("temperature_2m").and_then(|v| v.as_array());
        let h_codes = hobj.get("weather_code").and_then(|v| v.as_array());
        let h_pops = hobj.get("precipitation_probability").and_then(|v| v.as_array());
        let h_days = hobj.get("is_day").and_then(|v| v.as_array());

        if let (Some(ht), Some(htmp), Some(hcd)) = (h_times, h_temps, h_codes) {
            let cur_time_prefix = cur
                .get("time")
                .and_then(|v| v.as_str())
                .map(|s| s.get(..13.min(s.len())).unwrap_or(s))
                .unwrap_or("");
            let start_idx = if !cur_time_prefix.is_empty() {
                ht.iter()
                    .position(|t| t.as_str().map(|s| s.starts_with(cur_time_prefix)).unwrap_or(false))
                    .unwrap_or(0)
            } else {
                0
            };
            if let Some(p) = h_pops.and_then(|a| a.get(start_idx)).and_then(|v| v.as_f64()) {
                precip_pct = p.round().clamp(0.0, 100.0) as i32;
            }
            for step in 0..7 {
                let i = start_idx + step * 3;
                let (Some(ts), Some(t), Some(c)) = (
                    ht.get(i).and_then(|v| v.as_str()),
                    htmp.get(i).and_then(|v| v.as_f64()),
                    hcd.get(i).and_then(|v| v.as_i64()),
                ) else {
                    break;
                };
                let night = h_days
                    .and_then(|a| a.get(i))
                    .and_then(|v| v.as_i64())
                    .map(|d| d == 0)
                    .unwrap_or_else(|| {
                        let hr = extract_hour(ts);
                        !(6..20).contains(&hr)
                    });
                hourly.push(WeatherHour {
                    hour: extract_hour(ts),
                    temp: t.round() as i32,
                    code: c as i32,
                    night,
                });
            }
        }
    }

    let mut d_wday = Vec::new();
    let mut d_code = Vec::new();
    let mut d_hi = Vec::new();
    let mut d_lo = Vec::new();
    let mut d_pop = Vec::new();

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
            let p = dpop
                .and_then(|a| a.get(idx))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0)
                .round()
                .clamp(0.0, 100.0) as i32;
            d_pop.push(p);
        }
    }

    Some(WeatherMetrics {
        city: resolved_name,
        temp: (temp * 10.0).round() / 10.0,
        feels: (feels * 10.0).round() / 10.0,
        code,
        is_night,
        hum,
        wind_kmh,
        wind_dir,
        precip_pct,
        sunrise,
        sunset,
        hi: (hi * 10.0).round() / 10.0,
        lo: (lo * 10.0).round() / 10.0,
        hourly,
        d_wday,
        d_code,
        d_hi,
        d_lo,
        d_pop,
    })
}

/// Restituisce il meteo e, se la localita' non aveva coordinate, quella trovata cercando il nome
fn fetch_weather(loc: &WeatherLocation) -> (Option<WeatherMetrics>, Option<CitySearchResult>) {
    let (name, lat, lon, resolved) = match loc.coords {
        Some((lat, lon)) => (loc.name.clone(), lat, lon, None),
        None => {
            let Some(found) = geocode_first(&loc.name) else {
                return (None, None);
            };
            (found.name.clone(), found.latitude, found.longitude, Some(found))
        }
    };
    let wx = http_json(&forecast_url(lat, lon)).and_then(|v| parse_forecast(&name, &v));
    (wx, resolved)
}

impl WeatherWatcher {
    pub fn new(initial: WeatherLocation) -> Self {
        let pair = Arc::new((
            Mutex::new(WeatherState {
                loc: initial,
                latest: None,
                resolved: None,
                dirty: true,
            }),
            Condvar::new(),
        ));
        let p_clone = Arc::clone(&pair);
        spawn_supervised("meteo", move || loop {
            let loc = {
                let mut st = p_clone.0.lock_ok();
                st.dirty = false;
                st.loc.clone()
            };
            let (wx, resolved) = fetch_weather(&loc);
            {
                let mut st = p_clone.0.lock_ok();
                // Se nel frattempo la localita' e' cambiata, il risultato non vale piu'
                if st.loc == loc {
                    if let Some(found) = resolved {
                        st.loc.coords = Some((found.latitude, found.longitude));
                        st.loc.name = found.name.clone();
                        st.resolved = Some(found);
                    }
                    if wx.is_some() {
                        st.latest = wx;
                    }
                }
            }
            let guard = p_clone.0.lock_ok();
            if !guard.dirty {
                // Ogni 15 minuti; se l'ultimo tentativo e' fallito si riprova dopo 1 minuto
                let wait = if guard.latest.is_some() { 900 } else { 60 };
                let _ = p_clone.1.wait_timeout(guard, Duration::from_secs(wait));
            }
        });
        Self { pair }
    }

    pub fn set_location(&self, loc: WeatherLocation) {
        if loc.name.trim().is_empty() {
            return;
        }
        let mut st = self.pair.0.lock_ok();
        if st.loc != loc || st.latest.is_none() {
            st.loc = loc;
            st.latest = None;
            st.dirty = true;
            self.pair.1.notify_all();
        }
    }

    /// Localita' trovata cercando un nome senza coordinate (da salvare nella configurazione)
    pub fn take_resolved(&self) -> Option<CitySearchResult> {
        self.pair.0.lock_ok().resolved.take()
    }

    pub fn get(&self) -> Option<WeatherMetrics> {
        self.pair.0.lock_ok().latest.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_sample_forecast() {
        let v: serde_json::Value = serde_json::from_str(
            r#"{
                "current":{
                    "time":"2026-12-03T21:30",
                    "temperature_2m":18.44,
                    "apparent_temperature":16.8,
                    "relative_humidity_2m":61,
                    "weather_code":2,
                    "wind_speed_10m":12.26,
                    "wind_direction_10m":48,
                    "is_day":0
                },
                "hourly":{
                    "time":[
                        "2026-12-03T20:00","2026-12-03T21:00","2026-12-03T22:00","2026-12-03T23:00",
                        "2026-12-04T00:00","2026-12-04T01:00","2026-12-04T02:00","2026-12-04T03:00",
                        "2026-12-04T04:00","2026-12-04T05:00","2026-12-04T06:00","2026-12-04T07:00"
                    ],
                    "temperature_2m":[19,18.2,17,16,15,14.1,13,12.4,12,11,10,9.8],
                    "weather_code":[2,2,2,1,0,0,0,3,3,3,1,1],
                    "precipitation_probability":[0,15,10,5,0,0,0,20,30,10,0,0],
                    "is_day":[0,0,0,0,0,0,0,0,0,0,1,1]
                },
                "daily":{
                    "time":["2026-12-03","2026-12-04","2026-12-05"],
                    "weather_code":[2,61,3],
                    "temperature_2m_max":[19.2,17.6,16.1],
                    "temperature_2m_min":[11.0,10.4,9.5],
                    "precipitation_probability_max":[20,70,10],
                    "sunrise":["2026-12-03T07:01","2026-12-04T07:02","2026-12-05T07:03"],
                    "sunset":["2026-12-03T16:45","2026-12-04T16:45","2026-12-05T16:45"]
                }
            }"#,
        )
        .unwrap();
        let m = parse_forecast("Catania", &v).unwrap();
        assert_eq!(m.city, "Catania");
        assert_eq!(m.temp, 18.4);
        assert_eq!(m.feels, 16.8);
        assert!(m.is_night);
        assert_eq!(m.hum, 61);
        assert_eq!(m.wind_dir, "NE");
        assert_eq!(m.precip_pct, 15);
        assert_eq!(m.sunrise, "07:01");
        assert_eq!(m.sunset, "16:45");
        assert_eq!(m.hourly.len(), 4); // ore 21, 00, 03, 06
        assert_eq!(m.hourly[0].hour, 21);
        assert_eq!(m.hourly[1].hour, 0);
        assert!(!m.hourly[3].night);
        assert_eq!(m.d_wday, vec![5, 6]); // venerdi', sabato
        assert_eq!(m.d_hi, vec![18, 16]);
        assert_eq!(m.d_pop, vec![70, 10]);
    }

    #[test]
    fn forecast_url_uses_coords_and_no_invalid_current_pop() {
        let u = forecast_url(37.502669, 15.087269);
        assert!(u.contains("latitude=37.5027&longitude=15.0873"));
        assert!(u.contains("hourly=temperature_2m,weather_code,precipitation_probability,is_day"));
        assert!(!u.contains("current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m,wind_direction_10m,is_day,precipitation_probability"));
    }

    #[test]
    fn cardinal_directions() {
        assert_eq!(deg_to_cardinal(0.0), "N");
        assert_eq!(deg_to_cardinal(45.0), "NE");
        assert_eq!(deg_to_cardinal(225.0), "SO");
        assert_eq!(deg_to_cardinal(359.0), "N");
    }
}
