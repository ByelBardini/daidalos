//! Os testes das datas: idade relativa, data completa e prazos da lixeira.

use super::*;

/// 2026-12-02 00:00 UTC.
const DEC_2_MIDNIGHT: i64 = 1_796_169_600_000;
const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

fn at(millis: i64) -> UnixMillis {
    UnixMillis::new(millis)
}

fn age(then: i64, now: i64) -> RelativeAge {
    relative_age(
        at(then),
        LocalNow {
            at: at(now),
            offset: UtcOffset::UTC,
        },
    )
}

fn translator() -> Translator {
    Translator::pt_br().expect("the embedded pt-BR files load")
}

#[test]
fn under_a_minute_is_just_now() {
    assert_eq!(age(0, 59_000), RelativeAge::JustNow);
}

#[test]
fn a_clock_behind_the_edit_is_just_now() {
    assert_eq!(age(DAY, 0), RelativeAge::JustNow);
}

#[test]
fn sixty_one_seconds_is_one_minute() {
    assert_eq!(age(0, 61_000), RelativeAge::Minutes(1));
}

#[test]
fn twenty_three_hours_59_on_the_same_day_is_23_hours() {
    let then = DEC_2_MIDNIGHT;
    assert_eq!(
        age(then, then + 23 * HOUR + 59 * MINUTE),
        RelativeAge::Hours(23)
    );
}

#[test]
fn last_night_seen_this_morning_is_yesterday() {
    let then = DEC_2_MIDNIGHT - HOUR;
    assert_eq!(age(then, DEC_2_MIDNIGHT + 8 * HOUR), RelativeAge::Yesterday);
}

#[test]
fn six_days_is_six_days_and_seven_is_one_week() {
    let then = DEC_2_MIDNIGHT;
    assert_eq!(age(then, then + 6 * DAY), RelativeAge::Days(6));
    assert_eq!(age(then, then + 7 * DAY), RelativeAge::Weeks(1));
}

#[test]
fn five_weeks_turn_into_calendar_months() {
    let then = DEC_2_MIDNIGHT;
    assert_eq!(age(then, then + 35 * DAY), RelativeAge::Months(1));
}

#[test]
fn twelve_calendar_months_are_one_year() {
    let then = DEC_2_MIDNIGHT;
    assert_eq!(age(then, then + 365 * DAY), RelativeAge::Years(1));
}

#[test]
fn the_calendar_day_follows_the_local_offset() {
    // 01:00 UTC do dia 2 é 22:00 do dia 1 em −03:00: o "ontem" muda.
    let offset = UtcOffset::from_minutes(-180).expect("-03:00 is valid");
    let now = LocalNow {
        at: at(DEC_2_MIDNIGHT + 13 * HOUR),
        offset,
    };
    let then = at(DEC_2_MIDNIGHT + HOUR);
    assert_eq!(relative_age(then, now), RelativeAge::Yesterday);
}

#[test]
fn minutes_use_the_fluent_plural() {
    let translator = translator();
    assert_eq!(
        format_edited(&translator, RelativeAge::Minutes(1)),
        "editado há 1 minuto"
    );
    assert_eq!(
        format_edited(&translator, RelativeAge::Minutes(12)),
        "editado há 12 minutos"
    );
}

#[test]
fn every_age_has_its_text() {
    let translator = translator();
    let texts = [
        (RelativeAge::JustNow, "editado agora há pouco"),
        (RelativeAge::Hours(1), "editado há 1 hora"),
        (RelativeAge::Yesterday, "editado ontem"),
        (RelativeAge::Weeks(2), "editado há 2 semanas"),
        (RelativeAge::Months(1), "editado há 1 mês"),
        (RelativeAge::Months(3), "editado há 3 meses"),
        (RelativeAge::Years(2), "editado há 2 anos"),
    ];
    for (age, text) in texts {
        assert_eq!(format_edited(&translator, age), text);
    }
}

#[test]
fn full_date_reads_the_local_calendar() {
    let edited = at(DEC_2_MIDNIGHT + 14 * HOUR + 8 * MINUTE);
    let text = format_full_date(&translator(), edited, UtcOffset::UTC);
    assert_eq!(text, "2 de dezembro de 2026, 14:08");
    let offset = UtcOffset::from_minutes(-180).expect("-03:00 is valid");
    let text = format_full_date(&translator(), at(DEC_2_MIDNIGHT), offset);
    assert_eq!(text, "1 de dezembro de 2026, 21:00");
}

#[test]
fn days_until_rounds_up() {
    let now = DEC_2_MIDNIGHT;
    assert_eq!(days_until(at(now + 29 * DAY + HOUR), at(now)), 30);
    assert_eq!(days_until(at(now + 23 * HOUR), at(now)), 1);
    assert_eq!(days_until(at(now + 30 * DAY), at(now)), 30);
}

#[test]
fn days_until_a_due_purge_is_still_one() {
    assert_eq!(days_until(at(DEC_2_MIDNIGHT), at(DEC_2_MIDNIGHT)), 1);
    assert_eq!(days_until(at(DEC_2_MIDNIGHT - HOUR), at(DEC_2_MIDNIGHT)), 1);
}

#[test]
fn deleted_reads_today_yesterday_and_days_with_the_gender() {
    let translator = translator();
    let now = LocalNow {
        at: at(DEC_2_MIDNIGHT + 14 * HOUR),
        offset: UtcOffset::UTC,
    };
    let texts = [
        (TrashKind::Folder, DEC_2_MIDNIGHT + HOUR, "apagada hoje"),
        (TrashKind::Map, DEC_2_MIDNIGHT - HOUR, "apagado ontem"),
        (
            TrashKind::Map,
            DEC_2_MIDNIGHT - 12 * DAY,
            "apagado há 12 dias",
        ),
        (
            TrashKind::Folder,
            DEC_2_MIDNIGHT - 4 * DAY,
            "apagada há 4 dias",
        ),
    ];
    for (kind, deleted, text) in texts {
        assert_eq!(format_deleted(&translator, kind, at(deleted), now), text);
    }
}

#[test]
fn purge_in_says_tomorrow_on_the_last_day() {
    let translator = translator();
    let now = at(DEC_2_MIDNIGHT);
    let in_20_hours = at(DEC_2_MIDNIGHT + 20 * HOUR);
    assert_eq!(
        format_purge_in(&translator, in_20_hours, now),
        "some amanhã"
    );
    let in_18_days = at(DEC_2_MIDNIGHT + 18 * DAY);
    assert_eq!(
        format_purge_in(&translator, in_18_days, now),
        "some em 18 dias"
    );
}

#[test]
fn offset_past_14_hours_is_refused_citing_it() {
    let error = UtcOffset::from_minutes(-900).expect_err("-15:00 is out of range");
    assert_eq!(
        error.to_string(),
        "UTC offset must be -840..=840 minutes, got -900"
    );
}

#[test]
fn civil_date_handles_leap_days_and_dates_before_1970() {
    let leap = civil_from_days(DEC_2_MIDNIGHT / DAY - 1_007);
    assert_eq!(
        leap,
        CivilDate {
            year: 2024,
            month: 2,
            day: 29
        }
    );
    let before = civil_from_days(-1);
    assert_eq!(
        before,
        CivilDate {
            year: 1969,
            month: 12,
            day: 31
        }
    );
}
