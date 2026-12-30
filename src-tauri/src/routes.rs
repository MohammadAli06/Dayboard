use super::*;
use dayboard_core::model::{TrafficBasis, TravelMode};
use reqwest::Url;
use serde_json::{json, Value};
#[cfg(windows)]
fn credential() -> Result<keyring::Entry, String> {
    keyring::Entry::new("dev.dayboard.desktop", "google-routes")
        .map_err(|_| "Credential Manager unavailable".into())
}
#[cfg(windows)]
fn key() -> Result<Option<String>, String> {
    match credential()?.get_password() {
        Ok(k) => Ok(Some(k)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err("Cannot read Credential Manager".into()),
    }
}
#[cfg(not(windows))]
fn key() -> Result<Option<String>, String> {
    Err(
        "Google Routes key storage requires Windows. Manual times and Maps remain available."
            .into(),
    )
}
#[tauri::command]
pub fn google_routes_status() -> Result<bool, String> {
    Ok(key()?.is_some())
}
#[tauri::command]
pub fn set_google_routes_key(key: String) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() || key.len() > 512 || !key.bytes().all(|c| c.is_ascii_graphic()) {
        return Err("Check the API key".into());
    }
    #[cfg(windows)]
    {
        credential()?
            .set_password(key)
            .map_err(|_| "Could not save key".into())
    }
    #[cfg(not(windows))]
    {
        Err("Requires Windows Credential Manager".into())
    }
}
#[tauri::command]
pub fn clear_google_routes_key() -> Result<(), String> {
    #[cfg(windows)]
    {
        if key()?.is_some() {
            credential()?
                .delete_credential()
                .map_err(|_| "Could not remove key")?;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("Requires Windows Credential Manager".into())
    }
}
fn directions(a: &str, b: &str, mode: TravelMode) -> Url {
    let mut url = Url::parse("https://www.google.com/maps/dir/").unwrap();
    url.query_pairs_mut()
        .append_pair("api", "1")
        .append_pair("origin", a)
        .append_pair("destination", b)
        .append_pair(
            "travelmode",
            if mode == TravelMode::Car {
                "driving"
            } else {
                "bicycling"
            },
        );
    url
}
#[tauri::command]
pub async fn open_maps_directions(
    state: tauri::State<'_, State>,
    origin: String,
    destination: String,
    mode: TravelMode,
) -> Result<(), String> {
    let (a, b) = state
        .core
        .lock()
        .await
        .addresses(&origin, &destination)
        .map_err(|e| e.to_string())?;
    open_external(directions(&a, &b, mode).as_str())
}
fn request(a: &str, b: &str, mode: TravelMode, departure: Option<chrono::DateTime<Utc>>) -> Value {
    let mut body =
        json!({"origin":{"address":a},"destination":{"address":b},"travelMode":"BICYCLE"});
    if mode == TravelMode::Car {
        body["travelMode"] = json!("DRIVE");
        body["routingPreference"] = json!("TRAFFIC_AWARE");
        if let Some(time) = departure {
            body["departureTime"] = json!(time);
        }
    }
    body
}
fn minutes(v: &Value) -> Result<u32, String> {
    v.as_str()
        .and_then(|s| s.strip_suffix('s'))
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|n| *n > 0.0 && *n <= 86400.0)
        .map(|s| (s / 60.).ceil() as u32)
        .ok_or_else(|| "Invalid route duration".into())
}
pub async fn live(app: &tauri::AppHandle, id: &str) -> Result<(), String> {
    let state = app.state::<State>();
    let d = state
        .core
        .lock()
        .await
        .departures()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|d| d.id == id && d.active && d.remind && d.mode == TravelMode::Car)
        .ok_or("Trip changed")?;
    refresh(
        app,
        &state,
        d.origin_place_id,
        d.destination_place_id,
        d.mode,
        true,
    )
    .await
}
#[tauri::command]
pub async fn refresh_travel_estimate(
    app: tauri::AppHandle,
    state: tauri::State<'_, State>,
    origin: String,
    destination: String,
    mode: TravelMode,
) -> Result<(), String> {
    refresh(&app, &state, origin, destination, mode, false).await
}
async fn refresh(
    app: &tauri::AppHandle,
    state: &State,
    origin: String,
    destination: String,
    mode: TravelMode,
    live: bool,
) -> Result<(), String> {
    let read = |core: &Core| -> Result<_, String> {
        let s = core.settings().map_err(|e| e.to_string())?;
        if !s.google_routes_enabled || (live && !s.travel_live_refresh) {
            return Err("Google Routes is turned off".into());
        }
        core.addresses(&origin, &destination)
            .map_err(|e| e.to_string())
    };
    let (pair, departure) = {
        let core = state.core.lock().await;
        let pair = read(&core)?;
        let departure = if !live && mode == TravelMode::Car {
            core.next_car_leave(&origin, &destination, Utc::now())
                .map_err(|e| e.to_string())?
        } else {
            None
        };
        (pair, departure)
    };
    let secret = key()?.ok_or("Add a Google Routes key in Travel preferences")?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .retry(reqwest::retry::never())
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Network unavailable")?;
    let res = client
        .post("https://routes.googleapis.com/directions/v2:computeRoutes")
        .header("X-Goog-Api-Key", secret)
        .header(
            "X-Goog-FieldMask",
            "routes.duration,routes.staticDuration,routes.distanceMeters",
        )
        .json(&request(&pair.0, &pair.1, mode, departure))
        .send()
        .await
        .map_err(|e| {
            if e.is_timeout() {
                "Route request timed out"
            } else {
                "Cannot reach Google Routes"
            }
        })?;
    match res.status().as_u16() {
        200 => {}
        401 | 403 => return Err("Check your key and Routes API access".into()),
        429 => return Err("Google Routes quota reached".into()),
        _ => return Err("Google Routes could not calculate this trip".into()),
    }
    let body: Value = res.json().await.map_err(|_| "Invalid route response")?;
    let route = body
        .pointer("/routes/0")
        .ok_or("No route found. Check addresses and travel mode.")?;
    let mut core = state.core.lock().await;
    if read(&core)? != pair {
        return Err("Address changed. Refresh again.".into());
    }
    core.cache_estimate(
        &origin,
        &destination,
        mode,
        minutes(&route["duration"])?,
        route.get("staticDuration").map(minutes).transpose()?,
        route["distanceMeters"]
            .as_u64()
            .and_then(|n| n.try_into().ok()),
        if departure.is_some() {
            TrafficBasis::Predicted
        } else if mode == TravelMode::Car {
            TrafficBasis::Live
        } else {
            TrafficBasis::Static
        },
        Actor::Ui,
        Utc::now(),
    )
    .map_err(|e| e.to_string())?;
    drop(core);
    state.changed.notify_one();
    let _ = app.emit("dayboard:changed", ());
    Ok(())
}
#[test]
fn routes_are_mode_specific() {
    let time = Utc::now() + chrono::Duration::hours(1);
    let bike = request("A", "B", TravelMode::Bicycle, Some(time));
    assert!(bike.get("departureTime").is_none());
    assert_eq!(
        request("A", "B", TravelMode::Car, Some(time))["departureTime"],
        json!(time)
    );
    assert!(bike.get("routingPreference").is_none());
    assert_eq!(bike["travelMode"], "BICYCLE");
    assert_eq!(
        request("A", "B", TravelMode::Car, None)["routingPreference"],
        "TRAFFIC_AWARE"
    );
    assert_eq!(minutes(&json!("60.1s")).unwrap(), 2);
    assert!(minutes(&json!("NaNs")).is_err());
    assert!(directions("A & B", "C", TravelMode::Car)
        .as_str()
        .contains("A+%26+B&destination=C&travelmode=driving"));
}
