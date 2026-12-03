mod common;

use common::dec;
use copilot_meter::usage::ModelUsage;
use copilot_meter::view::{ModelShare, Tab, model_shares, period};
use time::{Date, Month};

fn m(name: &str, credits: f64) -> ModelUsage {
    ModelUsage {
        model: name.into(),
        credits,
    }
}

fn s(name: &str, credits: f64, share: f64) -> ModelShare {
    ModelShare {
        name: name.into(),
        credits,
        share,
    }
}

fn jan1() -> Date {
    Date::from_calendar_date(2027, Month::January, 1).unwrap()
}

#[test]
fn today_is_one_day() {
    assert_eq!(period(Tab::Today, dec(3)), (dec(3), dec(4)));
}

#[test]
fn month_runs_from_the_first_to_the_first_of_next_month() {
    assert_eq!(period(Tab::Month, dec(10)), (dec(1), jan1()));
}

#[test]
fn weeks_are_monday_to_sunday_clipped_to_the_month() {
    assert_eq!(period(Tab::Week, dec(3)), (dec(1), dec(7))); // Dec 1 is a Tuesday
    assert_eq!(period(Tab::Week, dec(10)), (dec(7), dec(14)));
    assert_eq!(period(Tab::Week, dec(30)), (dec(28), jan1()));
}

#[test]
fn shares_are_fractions_of_the_total() {
    assert_eq!(
        model_shares(&[m("A", 75.0), m("B", 25.0)], 3),
        vec![s("A", 75.0, 0.75), s("B", 25.0, 0.25)]
    );
}

#[test]
fn models_beyond_the_top_n_are_lumped_into_other() {
    let rows = [
        m("A", 50.0),
        m("B", 30.0),
        m("C", 10.0),
        m("D", 6.0),
        m("E", 4.0),
    ];
    assert_eq!(
        model_shares(&rows, 3),
        vec![
            s("A", 50.0, 0.5),
            s("B", 30.0, 0.3),
            s("C", 10.0, 0.1),
            s("Other", 10.0, 0.1)
        ]
    );
}

#[test]
fn exactly_n_models_have_no_other_row() {
    let rows = [m("A", 1.0), m("B", 1.0), m("C", 2.0)];
    assert_eq!(model_shares(&rows, 3).len(), 3);
}

#[test]
fn no_usage_gives_no_rows() {
    assert_eq!(model_shares(&[], 3), vec![]);
}
