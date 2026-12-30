use chrono::{DateTime, Duration, Utc};
use dayboard_core::{model::*, Core};
use serde_json::json;
fn now() -> DateTime<Utc> {
    "2026-11-02T10:00:00Z".parse().unwrap()
}
fn run(c: &mut Core, cmd: Command) -> Response {
    c.execute(cmd, Actor::Ui, now()).unwrap()
}
fn place(c: &mut Core, name: &str, home: bool) -> String {
    let Response::Place(x) = run(
        c,
        Command::SavePlace {
            id: None,
            name: name.into(),
            address: name.into(),
            is_home: home,
            notes: String::new(),
        },
    ) else {
        panic!()
    };
    x.id
}
#[test]
fn chat_timezone_and_multiple_durable_alerts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.db");
    let mut c = Core::open(&path).unwrap();
    let mut s = c.settings().unwrap();
    s.timezone = "Asia/Kolkata".into();
    run(&mut c, Command::SaveSettings(s));
    let count = c.event_count().unwrap();
    let Response::Reminder(r) = run(
        &mut c,
        Command::ParseReminder {
            text: "Remind me to leave for the dentist tomorrow at 4 PM.".into(),
        },
    ) else {
        panic!()
    };
    assert_eq!(r.title, "leave for the dentist");
    assert_eq!(r.at, now() + Duration::minutes(1470));
    assert_eq!(c.event_count().unwrap(), count);
    let create = |t: &str| Command::CreateReminders {
        title: "Leave".into(),
        times: vec!["2026-11-02T16:00".into(), t.into()],
        task_id: None,
    };
    assert!(c.execute(create("bad"), Actor::Ui, now()).is_err());
    assert_eq!(c.event_count().unwrap(), count);
    run(&mut c, create("2026-11-02T16:30"));
    let w = c.wakeup_at(now()).unwrap().unwrap();
    assert_eq!(w.at, now() + Duration::minutes(30));
    c.deliver_alert(&w, w.at).unwrap();
    drop(c);
    let mut c = Core::open(path).unwrap();
    assert!(c.reminders().unwrap()[0].pending);
    let act = |snooze_min| Command::ReminderAction {
        id: w.entity_id.clone(),
        snooze_min,
        dry_run: false,
    };
    c.execute(act(Some(5)), Actor::Ui, w.at).unwrap();
    let again = c.wakeup_at(w.at).unwrap().unwrap();
    assert_eq!(again.at, w.at + Duration::minutes(5));
    c.deliver_alert(&again, again.at).unwrap();
    c.execute(act(None), Actor::Ui, again.at).unwrap();
    assert_eq!(
        c.wakeup_at(again.at).unwrap().unwrap().at,
        now() + Duration::hours(1)
    );
}
#[test]
fn overnight_trip_and_single_refresh() {
    let mut c = Core::memory().unwrap();
    let a = place(&mut c, "Home", true);
    let b = place(&mut c, "Gym", false);
    let Response::Departure(d)=run(&mut c,serde_json::from_value(json!({"command":"save_departure","input":{"title":"Gym","origin_place_id":a,"destination_place_id":b,"weekdays":2,"arrive_time":"00:10","buffer_min":5,"active":true,"remind":true,"notes":""}})).unwrap())else{panic!()};
    assert_eq!(d.mode, TravelMode::Bicycle);
    assert!(c
        .execute(
            Command::DeletePlace {
                id: b.clone(),
                dry_run: true
            },
            Actor::User,
            now()
        )
        .is_err());
    let estimate = |mode, duration_min| Command::SetTravelEstimate {
        origin_place_id: a.clone(),
        destination_place_id: b.clone(),
        mode,
        duration_min,
    };
    assert!(c.wakeup_at(now()).unwrap().is_none());
    run(&mut c, estimate(TravelMode::Bicycle, 20));
    let Response::Snapshot(s) = run(&mut c, Command::Snapshot { search: None }) else {
        panic!()
    };
    assert_eq!(
        s.today_departures[0].leave_utc,
        Some(now() + Duration::minutes(825))
    );
    assert!(s.tasks.is_empty());
    run(
        &mut c,
        Command::SetDepartureMode {
            id: d.id,
            mode: TravelMode::Car,
        },
    );
    assert!(c.wakeup_at(now()).unwrap().is_none());
    run(&mut c, estimate(TravelMode::Car, 12));
    let w = c.wakeup_at(now()).unwrap().unwrap();
    assert_eq!(w.kind, WakeupKind::Departure);
    let mut s = c.settings().unwrap();
    s.google_routes_enabled = true;
    s.travel_live_refresh = true;
    run(&mut c, Command::SaveSettings(s));
    let refresh = c.wakeup_at(now()).unwrap().unwrap();
    assert_eq!(refresh.kind, WakeupKind::TravelRefresh);
    assert_eq!(refresh.at, w.at - Duration::minutes(15));
    c.mark_wakeup_delivered(&refresh, refresh.at).unwrap();
    assert_eq!(c.wakeup_at(refresh.at).unwrap().unwrap().at, w.at);
    run(&mut c, estimate(TravelMode::Car, 15));
    let alert = c.wakeup_at(refresh.at).unwrap().unwrap();
    assert_eq!(alert.at, w.at - Duration::minutes(3));
    c.deliver_alert(&alert, alert.at).unwrap();
    assert!(c
        .wakeup_at(alert.at)
        .unwrap()
        .is_none_or(|x| x.key != w.key));
    let mut copy = Core::memory().unwrap();
    copy.import_json(&c.export_json().unwrap(), Actor::Ui, now())
        .unwrap();
    assert_eq!(copy.places().unwrap().len(), 2);
    assert_eq!(copy.travel_estimates().unwrap().len(), 2);
    assert_eq!(copy.departures().unwrap().len(), 1);
}
#[test]
fn upgrade_v6_and_home_transfer() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("upgrade.db");
    drop(Core::open(&path).unwrap());
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch("DROP TABLE reminders; DROP TABLE places; DROP TABLE departures; DROP TABLE travel_estimates; PRAGMA user_version=6;").unwrap();
    drop(conn);
    let mut c = Core::open(&path).unwrap();
    let first = place(&mut c, "First", true);
    let second = place(&mut c, "Second", true);
    let p = c.places().unwrap();
    assert_eq!(p[0].id, second);
    assert!(!p[1].is_home);
    let count = c.event_count().unwrap();
    run(
        &mut c,
        Command::DeletePlace {
            id: first,
            dry_run: true,
        },
    );
    assert_eq!(count, c.event_count().unwrap());
    let mut old = serde_json::to_value(c.export_bundle().unwrap()).unwrap();
    for key in ["places", "travel_estimates", "departures", "reminders"] {
        old.as_object_mut().unwrap().remove(key);
    }
    c.import_json(&old.to_string(), Actor::Ui, now()).unwrap();
}

#[test]
fn dst_relative_and_linked_alerts() {
    let mut c = Core::memory().unwrap();
    let Response::Reminder(r) = run(
        &mut c,
        Command::ParseReminder {
            text: "Remind me to stretch in 15 minutes".into(),
        },
    ) else {
        panic!()
    };
    assert_eq!(r.at, now() + Duration::minutes(15));
    let Response::Task(t) = run(
        &mut c,
        Command::CreateTask {
            text: "Read".into(),
            parent_id: None,
        },
    ) else {
        panic!()
    };
    run(
        &mut c,
        Command::CreateReminders {
            title: "Read".into(),
            task_id: Some(t.id.clone()),
            times: vec!["2026-11-02T11:00".into()],
        },
    );
    run(
        &mut c,
        Command::CompleteTask {
            id: t.id,
            completed: true,
        },
    );
    assert!(c.reminders().unwrap().is_empty());
    let a = place(&mut c, "Home", true);
    let b = place(&mut c, "Gym", false);
    run(
        &mut c,
        Command::SaveDeparture {
            id: None,
            title: "Gym".into(),
            origin_place_id: a,
            destination_place_id: b,
            mode: TravelMode::Bicycle,
            weekdays: 64,
            arrive_time: "02:30".into(),
            end_time: None,
            buffer_min: 5,
            remind: true,
            active: true,
            notes: String::new(),
        },
    );
    let trips = c
        .trips("2027-03-14".parse().unwrap(), chrono_tz::America::New_York)
        .unwrap();
    assert_eq!(
        trips[0].arrive_utc.to_rfc3339(),
        "2027-03-14T07:00:00+00:00"
    );
}

#[test]
fn task_popup_dismiss_does_not_complete_task() {
    let mut c = Core::memory().unwrap();
    let Response::Task(t) = run(
        &mut c,
        Command::CreateTask {
            text: "Read today 5pm".into(),
            parent_id: None,
        },
    ) else {
        panic!()
    };
    let w = c.wakeup_at(now()).unwrap().unwrap();
    assert_eq!(w.kind, WakeupKind::Task);
    c.deliver_alert(&w, w.at).unwrap();
    let r = c.reminders().unwrap().pop().unwrap();
    assert_eq!(r.task_id.as_ref(), Some(&t.id));
    assert!(c.wakeup_at(w.at).unwrap().is_none());
    c.execute(
        Command::ReminderAction {
            id: r.id,
            snooze_min: None,
            dry_run: false,
        },
        Actor::Ui,
        w.at,
    )
    .unwrap();
    assert!(c.reminders().unwrap().is_empty());
    let Response::Snapshot(s) = run(&mut c, Command::Snapshot { search: None }) else {
        panic!()
    };
    assert_eq!(s.tasks[0].status, t.status);
}
