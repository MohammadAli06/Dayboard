use super::*;
use chrono::{Duration, NaiveTime};
use serde::Serialize;
impl Core {
    pub(crate) fn travel_command(
        &mut self,
        c: Command,
        actor: Actor,
        now: DateTime<Utc>,
        tz: Tz,
    ) -> Result<Response> {
        match c {
            Command::ListPlaces => Ok(Response::Places(self.places()?)),
            Command::SavePlace {
                id,
                name,
                address,
                is_home,
                notes,
            } => {
                let old = existing(self.places()?, id.as_deref(), |x| &x.id)?;
                let x = Place {
                    id: id.unwrap_or_else(uid),
                    created_at: old.as_ref().map_or(now, |x| x.created_at),
                    updated_at: now,
                    deleted_at: None,
                    name,
                    address,
                    is_home,
                    notes,
                };
                self.save_places(old, x, actor, now)
            }
            Command::DeletePlace { id, dry_run } => {
                let old = required(self.places()?, &id, |x| &x.id)?;
                self.check_place_delete(&old)?;
                let mut x = old.clone();
                if !dry_run {
                    x.deleted_at = Some(now);
                    x.updated_at = now;
                    self.write_travel("places", &id, Some(&old), &x, true, actor, now)?;
                }
                Ok(Response::Place(x))
            }
            Command::ListDepartures => Ok(Response::Departures(self.departures()?)),
            Command::SaveDeparture {
                id,
                origin_place_id,
                destination_place_id,
                mode,
                title,
                weekdays,
                arrive_time,
                end_time,
                buffer_min,
                remind,
                active,
                notes,
            } => {
                let old = existing(self.departures()?, id.as_deref(), |x| &x.id)?;
                let x = Departure {
                    id: id.unwrap_or_else(uid),
                    created_at: old.as_ref().map_or(now, |x| x.created_at),
                    updated_at: now,
                    deleted_at: None,
                    origin_place_id,
                    destination_place_id,
                    mode,
                    title,
                    weekdays,
                    arrive_time,
                    end_time,
                    buffer_min,
                    remind,
                    active,
                    notes,
                };
                self.save_departures(old, x, actor, now)
            }
            Command::DeleteDeparture { id, dry_run } => {
                let old = required(self.departures()?, &id, |x| &x.id)?;
                let mut x = old.clone();
                if !dry_run {
                    x.deleted_at = Some(now);
                    x.updated_at = now;
                    self.write_travel("departures", &id, Some(&old), &x, true, actor, now)?;
                }
                Ok(Response::Departure(x))
            }
            Command::SetDepartureMode { id, mode } => {
                let old = required(self.departures()?, &id, |x| &x.id)?;
                let mut x = old.clone();
                x.mode = mode;
                x.updated_at = now;
                self.save_departures(Some(old), x, actor, now)
            }
            Command::SetTravelEstimate {
                origin_place_id,
                destination_place_id,
                mode,
                duration_min,
            } => self
                .cache_estimate(
                    &origin_place_id,
                    &destination_place_id,
                    mode,
                    duration_min,
                    None,
                    None,
                    TrafficBasis::Manual,
                    actor,
                    now,
                )
                .map(Response::TravelEstimate),
            Command::PreviewDeparture {
                origin_place_id,
                destination_place_id,
                mode,
                arrive_time,
                weekdays,
                buffer_min,
            } => {
                let day = now.with_timezone(&tz).date_naive();
                let minutes = self
                    .travel_estimates()?
                    .into_iter()
                    .find(|e| {
                        e.origin_place_id == origin_place_id
                            && e.destination_place_id == destination_place_id
                            && e.mode == mode
                    })
                    .map(|e| e.duration_min);
                let mut preview = None;
                if let Some(m) = minutes {
                    for i in 0..=7 {
                        let date = day + Duration::days(i);
                        if weekdays & schedule::weekday_bit(date) != 0 {
                            let at = arrival(date, &arrive_time, tz)?;
                            if at >= now {
                                preview = Some(leave(at, m, buffer_min));
                                break;
                            }
                        }
                    }
                }
                Ok(Response::DeparturePreview(preview))
            }
            Command::ParseReminder { text } => {
                Ok(Response::Reminder(parse_reminder(&text, now, tz)?))
            }
            Command::CreateReminders {
                title,
                times,
                task_id,
            } => {
                let title = validate_text(&title, 500, "reminder")?;
                if let Some(id) = &task_id {
                    let t = self.task(id)?;
                    if t.deleted_at.is_some() || !t.status.active() {
                        return invalid("Select an active task");
                    }
                }
                if !(1..=32).contains(&times.len()) {
                    return invalid("Choose 1 to 32 times");
                }
                let mut rows: Vec<Reminder> = vec![];
                let tx = self.conn.transaction()?;
                for time in times {
                    let at = parser::local_datetime(&time, tz)?;
                    if at <= now || rows.iter().any(|r| r.at == at) {
                        return invalid("Choose distinct future times");
                    }
                    let x = reminder(title.clone(), at, now, task_id.clone());
                    store(&tx, "reminders", &x.id, None, &x, false, actor, now)?;
                    rows.push(x)
                }
                tx.commit()?;
                Ok(Response::Reminders(rows))
            }
            Command::ReminderAction {
                id,
                snooze_min,
                dry_run,
            } => {
                let old = required(self.reminders()?, &id, |x| &x.id)?;
                let mut x = old.clone();
                if let Some(m) = snooze_min {
                    if !x.pending || !(1..=10080).contains(&m) {
                        return invalid("Snooze a due reminder for 1 to 10080 minutes");
                    }
                    x.pending = false;
                    x.at = now + Duration::minutes(m.into())
                } else {
                    x.deleted_at = Some(now)
                }
                x.updated_at = now;
                if !dry_run {
                    self.write_travel(
                        "reminders",
                        &id,
                        Some(&old),
                        &x,
                        x.deleted_at.is_some(),
                        actor,
                        now,
                    )?
                }
                Ok(Response::Reminder(x))
            }
            _ => invalid("Unknown travel command"),
        }
    }
    pub fn places(&self) -> Result<Vec<Place>> {
        self.load_entities("SELECT data FROM places WHERE deleted=0 ORDER BY json_extract(data,'$.is_home') DESC,json_extract(data,'$.name') COLLATE NOCASE")
    }
    pub fn departures(&self) -> Result<Vec<Departure>> {
        self.load_entities("SELECT data FROM departures WHERE deleted=0")
    }
    pub fn reminders(&self) -> Result<Vec<Reminder>> {
        let mut rows: Vec<Reminder> =
            self.load_entities("SELECT data FROM reminders WHERE deleted=0")?;
        if rows.iter().any(|r| r.task_id.is_some()) {
            let tasks = self.tasks()?;
            rows.retain(|r| {
                r.task_id.as_ref().is_none_or(|id| {
                    tasks
                        .iter()
                        .any(|t| t.id == *id && t.deleted_at.is_none() && t.status.active())
                })
            });
        }
        rows.sort_by_key(|r| r.at);
        Ok(rows)
    }
    pub fn travel_estimates(&self) -> Result<Vec<TravelEstimate>> {
        self.load_entities("SELECT data FROM travel_estimates WHERE deleted=0 AND json_extract(data,'$.origin_place_id') IN (SELECT id FROM places WHERE deleted=0) AND json_extract(data,'$.destination_place_id') IN (SELECT id FROM places WHERE deleted=0)")
    }
    pub fn addresses(&self, a: &str, b: &str) -> Result<(String, String)> {
        if a == b {
            return invalid("Choose two different places");
        }
        let p = self.places()?;
        let get = |id: &str| {
            p.iter()
                .find(|x| x.id == id)
                .map(|x| x.address.clone())
                .ok_or_else(|| Error::Validation("Choose a saved place".into()))
        };
        Ok((get(a)?, get(b)?))
    }
    fn check_place_delete(&self, x: &Place) -> Result<()> {
        let blockers: Vec<_> = self
            .departures()?
            .into_iter()
            .filter(|d| d.origin_place_id == x.id || d.destination_place_id == x.id)
            .map(|d| d.title)
            .collect();
        if !blockers.is_empty() {
            return invalid(&format!("Used by {}", blockers.join(", ")));
        }
        if x.is_home {
            return invalid("Choose another Home first");
        }
        Ok(())
    }
    fn save_places(
        &mut self,
        old: Option<Place>,
        mut x: Place,
        actor: Actor,
        now: DateTime<Utc>,
    ) -> Result<Response> {
        x.name = validate_text(&x.name, 120, "place name")?;
        x.address = validate_text(&x.address, 500, "address")?;
        x.notes = validate_note(x.notes)?;
        let places = self.places()?;
        let tx = self.conn.transaction()?;
        if x.is_home {
            for p in places.into_iter().filter(|p| p.is_home && p.id != x.id) {
                let mut other = p.clone();
                other.is_home = false;
                other.updated_at = now;
                store(&tx, "places", &p.id, Some(&p), &other, false, actor, now)?
            }
        }
        store(&tx, "places", &x.id, old.as_ref(), &x, false, actor, now)?;
        tx.commit()?;
        Ok(Response::Place(x))
    }
    fn save_departures(
        &mut self,
        old: Option<Departure>,
        mut x: Departure,
        actor: Actor,
        now: DateTime<Utc>,
    ) -> Result<Response> {
        self.addresses(&x.origin_place_id, &x.destination_place_id)?;
        x.title = validate_text(&x.title, 200, "departure title")?;
        x.notes = validate_note(x.notes)?;
        validate_trip(&x)?;
        self.write_travel("departures", &x.id, old.as_ref(), &x, false, actor, now)?;
        Ok(Response::Departure(x))
    }
    #[allow(clippy::too_many_arguments)]
    pub fn cache_estimate(
        &mut self,
        a: &str,
        b: &str,
        mode: TravelMode,
        duration_min: u32,
        static_duration_min: Option<u32>,
        distance_m: Option<u32>,
        traffic: TrafficBasis,
        actor: Actor,
        now: DateTime<Utc>,
    ) -> Result<TravelEstimate> {
        self.addresses(a, b)?;
        if !(1..=1440).contains(&duration_min)
            || static_duration_min.is_some_and(|m| !(1..=1440).contains(&m))
        {
            return invalid("Use 1 to 1440 minutes");
        }
        let old = self
            .travel_estimates()?
            .into_iter()
            .find(|x| x.origin_place_id == a && x.destination_place_id == b && x.mode == mode);
        let x = TravelEstimate {
            id: old.as_ref().map_or_else(uid, |x| x.id.clone()),
            created_at: old.as_ref().map_or(now, |x| x.created_at),
            updated_at: now,
            deleted_at: None,
            origin_place_id: a.into(),
            destination_place_id: b.into(),
            mode,
            duration_min,
            static_duration_min,
            distance_m,
            traffic,
            source: if traffic == TrafficBasis::Manual {
                EstimateSource::Manual
            } else {
                EstimateSource::GoogleRoutes
            },
        };
        self.write_travel(
            "travel_estimates",
            &x.id,
            old.as_ref(),
            &x,
            false,
            actor,
            now,
        )?;
        Ok(x)
    }
    #[allow(clippy::too_many_arguments)]
    fn write_travel<T: Serialize>(
        &mut self,
        table: &str,
        id: &str,
        old: Option<&T>,
        x: &T,
        deleted: bool,
        actor: Actor,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        store(&tx, table, id, old, x, deleted, actor, now)?;
        tx.commit()?;
        Ok(())
    }
    pub fn next_car_leave(
        &self,
        origin: &str,
        destination: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<DateTime<Utc>>> {
        let tz: Tz = self
            .settings()?
            .timezone
            .parse()
            .map_err(|_| Error::Validation("Invalid timezone".into()))?;
        Ok(self
            .trips(now.with_timezone(&tz).date_naive(), tz)?
            .into_iter()
            .filter(|t| {
                t.origin_place_id == origin
                    && t.destination_place_id == destination
                    && t.mode == TravelMode::Car
            })
            .filter_map(|t| t.leave_utc)
            .find(|at| *at > now))
    }
    pub fn trips(&self, today: NaiveDate, tz: Tz) -> Result<Vec<DepartureOccurrence>> {
        let estimates = self.travel_estimates()?;
        let mut rows = vec![];
        for d in self.departures()?.into_iter().filter(|d| d.active) {
            let travel_min = estimates
                .iter()
                .find(|e| {
                    e.origin_place_id == d.origin_place_id
                        && e.destination_place_id == d.destination_place_id
                        && e.mode == d.mode
                })
                .map(|e| e.duration_min);
            for i in 0..=8 {
                let date = today + Duration::days(i);
                if d.weekdays & schedule::weekday_bit(date) == 0 {
                    continue;
                }
                let arrive_utc = arrival(date, &d.arrive_time, tz)?;
                let leave_utc = travel_min.map(|m| leave(arrive_utc, m, d.buffer_min));
                if i >= 7
                    && leave_utc
                        .unwrap_or(arrive_utc)
                        .with_timezone(&tz)
                        .date_naive()
                        >= today + Duration::days(7)
                {
                    continue;
                }
                rows.push(DepartureOccurrence {
                    departure_id: d.id.clone(),
                    title: d.title.clone(),
                    date,
                    arrive_utc,
                    leave_utc,
                    end_utc: d
                        .end_time
                        .as_ref()
                        .map(|t| arrival(date, t, tz))
                        .transpose()?,
                    origin_place_id: d.origin_place_id.clone(),
                    destination_place_id: d.destination_place_id.clone(),
                    mode: d.mode,
                    travel_min,
                    buffer_min: d.buffer_min,
                })
            }
        }
        rows.sort_by_key(|x| x.leave_utc.unwrap_or(x.arrive_utc));
        Ok(rows)
    }
}
fn invalid<T>(msg: &str) -> Result<T> {
    Err(Error::Validation(msg.into()))
}
fn existing<T>(xs: Vec<T>, id: Option<&str>, key: impl Fn(&T) -> &String) -> Result<Option<T>> {
    id.map(|i| required(xs, i, key)).transpose()
}
fn required<T>(xs: Vec<T>, id: &str, key: impl Fn(&T) -> &String) -> Result<T> {
    xs.into_iter()
        .find(|x| key(x) == id)
        .ok_or_else(|| Error::Validation("Item no longer available".into()))
}
fn uid() -> String {
    ulid::Ulid::new().to_string()
}
fn arrival(d: NaiveDate, t: &str, tz: Tz) -> Result<DateTime<Utc>> {
    let time = NaiveTime::parse_from_str(t, "%H:%M")
        .map_err(|_| Error::Validation("Enter HH:MM".into()))?;
    Ok(schedule::resolve(tz, d.and_time(time)))
}
fn leave(at: DateTime<Utc>, m: u32, b: u32) -> DateTime<Utc> {
    at - Duration::minutes(i64::from(m) + i64::from(b))
}
pub(crate) fn validate_trip(d: &Departure) -> Result<()> {
    if !(1..=127).contains(&d.weekdays)
        || d.buffer_min > 240
        || d.origin_place_id == d.destination_place_id
    {
        return invalid("Check weekdays, places and buffer (0–240 minutes)");
    }
    if d.arrive_time.len() != 5 || d.end_time.as_ref().is_some_and(|t| t.len() != 5) {
        return invalid("Use HH:MM times");
    }
    schedule::parse_hhmm(&d.arrive_time).map_err(Error::Validation)?;
    if let Some(end) = &d.end_time {
        schedule::validate_times(&d.arrive_time, end).map_err(Error::Validation)?
    }
    Ok(())
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn store<T: Serialize>(
    tx: &Transaction,
    table: &str,
    id: &str,
    old: Option<&T>,
    x: &T,
    deleted: bool,
    actor: Actor,
    now: DateTime<Utc>,
) -> Result<()> {
    tx.execute(&format!("INSERT INTO {table}(id,data,deleted) VALUES(?1,?2,?3) ON CONFLICT(id) DO UPDATE SET data=excluded.data,deleted=excluded.deleted"),params![id,serde_json::to_string(x)?,deleted])?;
    Core::event(
        tx,
        actor,
        table,
        if deleted { "delete" } else { "save" },
        id,
        old,
        Some(x),
        now,
    )
}
pub(crate) fn reminder(
    title: String,
    at: DateTime<Utc>,
    now: DateTime<Utc>,
    task_id: Option<String>,
) -> Reminder {
    Reminder {
        id: uid(),
        title,
        at,
        pending: false,
        task_id,
        created_at: now,
        updated_at: now,
        deleted_at: None,
    }
}
fn parse_reminder(text: &str, now: DateTime<Utc>, tz: Tz) -> Result<Reminder> {
    static RELATIVE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^remind\s+me\s+(?:to\s+)?(.+?)\s+in\s+([0-9]{1,5})\s*(minutes?|mins?|hours?|hrs?)[.!]?$").unwrap()
    });
    if let Some(c) = RELATIVE.captures(text.trim()) {
        let n: i64 = c[2].parse().unwrap();
        let mins = if c[3].to_lowercase().starts_with('h') {
            n * 60
        } else {
            n
        };
        if mins == 0 {
            return invalid("Choose a positive interval");
        }
        let at = now + Duration::minutes(mins);
        let at = DateTime::from_timestamp(((at.timestamp() + 59) / 60) * 60, 0).unwrap();
        return Ok(reminder(
            validate_text(&c[1], 500, "reminder")?,
            at,
            now,
            None,
        ));
    }
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^remind\s+me\s+(?:to\s+)?(.+?)\s+(?:(today|tomorrow|[0-9]{4}-[0-9][0-9]-[0-9][0-9])\s+)?(?:at\s+)?([0-9]{1,2})(?::([0-9][0-9]))?\s*(am|pm)?[.!]?$").unwrap()
    });
    let c = RE
        .captures(text.trim())
        .ok_or_else(|| Error::Validation("Try “Remind me to leave tomorrow at 4 PM”".into()))?;
    let today = now.with_timezone(&tz).date_naive();
    let day = match c.get(2).map(|v| v.as_str().to_lowercase()).as_deref() {
        Some("tomorrow") => today + Duration::days(1),
        Some("today") | None => today,
        Some(d) => d
            .parse()
            .map_err(|_| Error::Validation("Invalid date".into()))?,
    };
    let mut hour: u32 = c[3].parse().unwrap();
    if let Some(s) = c.get(5) {
        if !(1..=12).contains(&hour) {
            return invalid("Use 1–12 with AM or PM");
        }
        hour = hour % 12
            + if s.as_str().eq_ignore_ascii_case("pm") {
                12
            } else {
                0
            }
    }
    let minute = c.get(4).map_or("00", |x| x.as_str());
    let at = parser::local_datetime(&format!("{day}T{hour:02}:{minute}"), tz)?;
    if at <= now {
        return invalid("Choose a future time and specify tomorrow if needed");
    }
    Ok(reminder(
        validate_text(&c[1], 500, "reminder")?,
        at,
        now,
        None,
    ))
}
