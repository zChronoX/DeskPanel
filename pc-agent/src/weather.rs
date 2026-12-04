use serde::{Deserialize, Serialize};
use crate::supervise::{spawn_supervised, LockExt};
use std::sync::{Arc, Condvar, Mutex};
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
        "https://api.open-meteo.com/v1/forecast?latitude={:.4}&longitude={:.4}&current=temperature_2m,relative_humidity_2m,weather_code,wind_speed_10m&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=6",
        lat, lon
    )
}

/// Converte la risposta di Open-Meteo nel blocco meteo del protocollo
pub fn parse_forecast(city: &str, wx: &serde_json::Value) -> Option<WeatherMetrics> {
    let resolved_name: String = city.chars().take(32).collect();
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
            r#"{"current":{"temperature_2m":18.44,"relative_humidity_2m":61,"weather_code":2,"wind_speed_10m":12.26},
                "daily":{"time":["2026-12-03","2026-12-04","2026-12-05"],"weather_code":[2,61,3],
                "temperature_2m_max":[19.2,17.6,16.1],"temperature_2m_min":[11.0,10.4,9.5]}}"#,
        )
        .unwrap();
        let m = parse_forecast("Catania", &v).unwrap();
        assert_eq!(m.city, "Catania");
        assert_eq!(m.temp, 18.4);
        assert_eq!(m.hum, 61);
        assert_eq!(m.d_wday, vec![5, 6]); // venerdi', sabato
        assert_eq!(m.d_hi, vec![18, 16]);
    }

    #[test]
    fn forecast_url_uses_coords() {
        let u = forecast_url(37.502669, 15.087269);
        assert!(u.contains("latitude=37.5027&longitude=15.0873"));
    }
}
