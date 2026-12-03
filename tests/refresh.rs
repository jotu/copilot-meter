mod common;

use std::cell::RefCell;
use std::collections::HashMap;

use common::{at, dec};
use copilot_meter::refresh::{ApiError, RefreshError, UsageApi, refresh};
use copilot_meter::store::{DayTotal, Snapshot, Store};
use copilot_meter::usage::ModelUsage;
use time::Date;

/// Hand-written fake of the billing API: canned per-day totals, and a record of calls.
#[derive(Default)]
struct FakeApi {
    days: RefCell<HashMap<Date, Vec<ModelUsage>>>,
    calls: RefCell<Vec<Date>>,
    failure: RefCell<Option<ApiError>>,
}

impl FakeApi {
    fn with_days(days: &[(u8, f64)]) -> Self {
        let api = Self::default();
        for &(d, credits) in days {
            api.set_day(d, credits);
        }
        api
    }
    /// A day's usage, all attributed to one model called "M" (none when there is no usage).
    fn set_day(&self, d: u8, credits: f64) {
        let usage = if credits > 0.0 {
            vec![model("M", credits)]
        } else {
            vec![]
        };
        self.days.borrow_mut().insert(dec(d), usage);
    }
    fn take_calls(&self) -> Vec<Date> {
        self.calls.take()
    }
}

impl UsageApi for FakeApi {
    fn fetch_day(&self, date: Date) -> Result<Vec<ModelUsage>, ApiError> {
        if let Some(err) = self.failure.borrow().clone() {
            return Err(err);
        }
        self.calls.borrow_mut().push(date);
        Ok(self.days.borrow().get(&date).cloned().unwrap_or_default())
    }
}

fn model(name: &str, credits: f64) -> ModelUsage {
    ModelUsage {
        model: name.into(),
        credits,
    }
}

#[test]
fn first_run_fetches_every_day_so_far_and_records_a_snapshot() {
    let store = Store::open_in_memory().unwrap();
    let api = FakeApi::with_days(&[(1, 0.0), (2, 5.0), (3, 10.0)]);

    let total = refresh(&store, &api, at(3, 9, 0)).unwrap();

    assert_eq!(total, 15.0);
    assert_eq!(api.take_calls(), vec![dec(1), dec(2), dec(3)]);
    assert_eq!(
        store.snapshots_between(at(3, 0, 0), at(4, 0, 0)).unwrap(),
        vec![Snapshot {
            at: at(3, 9, 0),
            month_total: 15.0
        }]
    );
    assert_eq!(
        store.days_in_month(2026, time::Month::December).unwrap(),
        vec![
            // Dec 1 settled (>= 2 days ago); Dec 2 (yesterday) and Dec 3 (today) may still change.
            DayTotal {
                date: dec(1),
                credits: 0.0,
                is_final: true
            },
            DayTotal {
                date: dec(2),
                credits: 5.0,
                is_final: false
            },
            DayTotal {
                date: dec(3),
                credits: 10.0,
                is_final: false
            },
        ]
    );
}

#[test]
fn settled_days_come_from_the_cache_and_only_yesterday_and_today_are_refetched() {
    let store = Store::open_in_memory().unwrap();
    let api = FakeApi::with_days(&[(1, 1.0), (2, 2.0), (3, 3.0), (4, 4.0), (5, 5.0)]);
    refresh(&store, &api, at(5, 9, 0)).unwrap();
    api.take_calls();
    api.set_day(5, 7.0); // more usage arrived since

    let total = refresh(&store, &api, at(5, 10, 0)).unwrap();

    assert_eq!(api.take_calls(), vec![dec(4), dec(5)]);
    assert_eq!(total, 1.0 + 2.0 + 3.0 + 4.0 + 7.0);
}

#[test]
fn a_day_cached_while_still_in_progress_is_refetched_once_it_has_settled() {
    let store = Store::open_in_memory().unwrap();
    let api = FakeApi::with_days(&[(1, 1.0), (2, 2.0), (3, 3.0), (4, 4.0), (5, 5.0)]);
    refresh(&store, &api, at(3, 9, 0)).unwrap(); // Dec 3 stored with a partial total
    api.set_day(3, 30.0); // the day's real total
    api.take_calls();

    // App wasn't running on Dec 4; next poll is on Dec 5.
    let total = refresh(&store, &api, at(5, 9, 0)).unwrap();

    // Dec 1 was settled when cached; Dec 2 and Dec 3 were not, so they are fetched again.
    assert_eq!(api.take_calls(), vec![dec(2), dec(3), dec(4), dec(5)]);
    assert_eq!(total, 1.0 + 2.0 + 30.0 + 4.0 + 5.0);
}

#[test]
fn unauthorized_is_reported_and_leaves_the_store_untouched() {
    let store = Store::open_in_memory().unwrap();
    let api = FakeApi::with_days(&[(1, 1.0)]);
    *api.failure.borrow_mut() = Some(ApiError::Unauthorized);

    let err = refresh(&store, &api, at(3, 9, 0)).unwrap_err();

    assert!(
        matches!(err, RefreshError::Api(ApiError::Unauthorized)),
        "got {err:?}"
    );
    assert!(
        store
            .snapshots_between(at(1, 0, 0), at(31, 0, 0))
            .unwrap()
            .is_empty()
    );
    assert!(
        store
            .days_in_month(2026, time::Month::December)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn transient_failure_after_earlier_success_keeps_the_previous_data() {
    let store = Store::open_in_memory().unwrap();
    let api = FakeApi::with_days(&[(1, 1.0), (2, 2.0), (3, 3.0)]);
    refresh(&store, &api, at(3, 9, 0)).unwrap();
    *api.failure.borrow_mut() = Some(ApiError::Transient("offline".into()));

    let err = refresh(&store, &api, at(3, 9, 5)).unwrap_err();

    assert!(
        matches!(err, RefreshError::Api(ApiError::Transient(_))),
        "got {err:?}"
    );
    let snaps = store.snapshots_between(at(3, 0, 0), at(4, 0, 0)).unwrap();
    assert_eq!(
        snaps,
        vec![Snapshot {
            at: at(3, 9, 0),
            month_total: 6.0
        }]
    );
}

#[test]
fn a_new_month_starts_from_zero() {
    let store = Store::open_in_memory().unwrap();
    let api = FakeApi::with_days(&[(1, 1.0), (2, 2.0), (3, 3.0)]);
    refresh(&store, &api, at(3, 9, 0)).unwrap();

    // Jan 1 2027, 00:05 UTC: the API has nothing for January yet.
    let jan1 = time::Date::from_calendar_date(2027, time::Month::January, 1).unwrap();
    let now = jan1.with_hms(0, 5, 0).unwrap().assume_utc();
    let total = refresh(&store, &FakeApi::default(), now).unwrap();

    assert_eq!(total, 0.0);
}

#[test]
fn refresh_stores_each_days_models_and_the_total_is_their_sum() {
    let store = Store::open_in_memory().unwrap();
    let api = FakeApi::default();
    api.days
        .borrow_mut()
        .insert(dec(1), vec![model("A", 3.0), model("B", 1.0)]);
    api.days.borrow_mut().insert(dec(2), vec![model("A", 2.0)]);

    let total = refresh(&store, &api, at(2, 9, 0)).unwrap();

    assert_eq!(total, 6.0);
    assert_eq!(
        store.models_between(dec(1), dec(3)).unwrap(),
        vec![model("A", 5.0), model("B", 1.0)]
    );
}

#[test]
fn settled_days_that_were_stored_before_models_existed_are_refetched_once() {
    let store = Store::open_in_memory().unwrap();
    // As an older version left it: a final total with no model rows.
    store.save_day(dec(1), 5.0, true).unwrap();
    let api = FakeApi::with_days(&[(1, 5.0)]);

    refresh(&store, &api, at(10, 9, 0)).unwrap();
    assert!(api.take_calls().contains(&dec(1)));
    assert_eq!(
        store.models_between(dec(1), dec(2)).unwrap(),
        vec![model("M", 5.0)]
    );

    // Now it has models, so it is served from the cache.
    refresh(&store, &api, at(10, 10, 0)).unwrap();
    assert!(!api.take_calls().contains(&dec(1)));
}

#[test]
fn a_settled_day_with_no_usage_is_not_refetched_forever() {
    let store = Store::open_in_memory().unwrap();
    let api = FakeApi::with_days(&[(1, 0.0)]);
    refresh(&store, &api, at(10, 9, 0)).unwrap();
    api.take_calls();

    refresh(&store, &api, at(10, 10, 0)).unwrap();

    assert!(!api.take_calls().contains(&dec(1)));
}
