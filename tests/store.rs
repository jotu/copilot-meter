mod common;

use common::at;
use copilot_meter::store::{DayTotal, Snapshot, Store};

#[test]
fn snapshots_round_trip_oldest_first_and_filter_by_range() {
    let store = Store::open_in_memory().unwrap();
    // Recorded out of order on purpose.
    store.record_snapshot(at(3, 12, 0), 220.5).unwrap();
    store.record_snapshot(at(3, 9, 0), 214.25).unwrap();
    store.record_snapshot(at(2, 23, 55), 0.0).unwrap();

    let got = store.snapshots_between(at(3, 0, 0), at(4, 0, 0)).unwrap();

    assert_eq!(
        got,
        vec![
            Snapshot {
                at: at(3, 9, 0),
                month_total: 214.25
            },
            Snapshot {
                at: at(3, 12, 0),
                month_total: 220.5
            },
        ]
    );
}

#[test]
fn day_totals_are_upserted_and_filtered_by_month() {
    use common::dec;
    use time::{Date, Month};

    let store = Store::open_in_memory().unwrap();
    store.save_day(dec(2), 10.0, false).unwrap();
    store.save_day(dec(1), 5.0, true).unwrap();
    store.save_day(dec(2), 12.5, true).unwrap(); // replaces the earlier value for Dec 2
    store
        .save_day(
            Date::from_calendar_date(2026, Month::November, 30).unwrap(),
            99.0,
            true,
        )
        .unwrap();

    let got = store.days_in_month(2026, Month::December).unwrap();

    assert_eq!(
        got,
        vec![
            DayTotal {
                date: dec(1),
                credits: 5.0,
                is_final: true
            },
            DayTotal {
                date: dec(2),
                credits: 12.5,
                is_final: true
            },
        ]
    );
}

#[test]
fn data_survives_reopening_the_file() {
    let path =
        std::env::temp_dir().join(format!("copilot-meter-test-{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&path);

    {
        let store = Store::open(&path).unwrap();
        store.record_snapshot(at(3, 9, 0), 214.25).unwrap();
        store.save_day(common::dec(3), 214.25, false).unwrap();
    }
    let store = Store::open(&path).unwrap();
    let snaps = store.snapshots_between(at(3, 0, 0), at(4, 0, 0)).unwrap();
    let days = store.days_in_month(2026, time::Month::December).unwrap();
    std::fs::remove_file(&path).unwrap();

    assert_eq!(
        snaps,
        vec![Snapshot {
            at: at(3, 9, 0),
            month_total: 214.25
        }]
    );
    assert_eq!(
        days,
        vec![DayTotal {
            date: common::dec(3),
            credits: 214.25,
            is_final: false
        }]
    );
}

#[test]
fn models_are_summed_per_model_over_a_date_range_largest_first() {
    use common::dec;
    use copilot_meter::usage::ModelUsage;
    let m = |name: &str, credits: f64| ModelUsage {
        model: name.into(),
        credits,
    };

    let store = Store::open_in_memory().unwrap();
    for (d, models) in [
        (1, vec![m("A", 1.0), m("B", 10.0)]),
        (2, vec![m("A", 2.0)]),
        (3, vec![m("A", 100.0)]), // outside the range below
    ] {
        store
            .save_day(dec(d), models.iter().map(|x| x.credits).sum(), true)
            .unwrap();
        store.save_day_models(dec(d), &models).unwrap();
    }
    // Saving again replaces that day's rows instead of adding to them.
    store.save_day_models(dec(2), &[m("A", 2.0)]).unwrap();

    assert_eq!(
        store.models_between(dec(1), dec(3)).unwrap(),
        vec![m("B", 10.0), m("A", 3.0)]
    );
}

#[test]
fn only_settled_days_with_models_count_as_complete() {
    use common::dec;
    let store = Store::open_in_memory().unwrap();
    store.save_day(dec(1), 1.0, true).unwrap(); // settled but no models yet
    store.save_day(dec(2), 1.0, true).unwrap();
    store.save_day_models(dec(2), &[]).unwrap(); // settled, models fetched (none used)
    store.save_day(dec(3), 1.0, false).unwrap();
    store.save_day_models(dec(3), &[]).unwrap(); // models fetched but the day isn't settled

    let complete = store.complete_days(2026, time::Month::December).unwrap();

    assert_eq!(
        complete.iter().map(|d| d.date).collect::<Vec<_>>(),
        vec![dec(2)]
    );
}

#[test]
fn a_database_created_before_models_existed_is_upgraded_in_place() {
    use common::dec;
    let path =
        std::env::temp_dir().join(format!("copilot-meter-old-{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&path);
    {
        let old = rusqlite::Connection::open(&path).unwrap();
        old.execute_batch(
            "CREATE TABLE days (date TEXT PRIMARY KEY, credits REAL NOT NULL, is_final INTEGER NOT NULL);
             CREATE TABLE snapshots (at_unix INTEGER NOT NULL, month_total REAL NOT NULL);
             INSERT INTO days VALUES ('2026-12-01', 5.0, 1);",
        )
        .unwrap();
    }

    let store = Store::open(&path).unwrap();

    // Old data is kept, but it is not "complete" until its models have been fetched.
    assert_eq!(
        store
            .days_in_month(2026, time::Month::December)
            .unwrap()
            .len(),
        1
    );
    assert!(
        store
            .complete_days(2026, time::Month::December)
            .unwrap()
            .is_empty()
    );
    store.save_day_models(dec(1), &[]).unwrap();
    assert_eq!(
        store
            .complete_days(2026, time::Month::December)
            .unwrap()
            .len(),
        1
    );
    let _ = std::fs::remove_file(&path);
}
