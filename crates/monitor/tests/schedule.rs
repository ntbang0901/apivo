use jiff::{Timestamp, civil::date, tz::TimeZone};
use s1post_monitor::{MOST_SLOTS, Schedule, ScheduleError};

/// Tính bằng mili giây.
const MINUTE: i64 = 60_000;

fn at(zone: &str, year: i16, month: i8, day: i8, hour: i8, minute: i8) -> i64 {
    let wall = date(year, month, day).at(hour, minute, 0, 0);
    let zone = TimeZone::get(zone).unwrap();
    zone.to_timestamp(wall).unwrap().as_millisecond()
}

fn shown(zone: &str, slots: &[i64]) -> Vec<String> {
    let zone = TimeZone::get(zone).unwrap();
    let show = |slot: &i64| {
        let time = Timestamp::from_millisecond(*slot).unwrap();
        time.to_zoned_datetime(zone.clone())
            .strftime("%d/%m %H:%M %:z")
            .to_string()
    };
    slots.iter().map(show).collect()
}

fn every_slot(schedule: &Schedule, after: i64, to: i64) -> Vec<i64> {
    let found = schedule.next(after, 10_000);
    found.into_iter().take_while(|slot| *slot <= to).collect()
}

/// So với cách tính từng phút một, quanh mọi kiểu đổi giờ.
#[test]
fn frequent_schedules_stay_right_around_clock_changes() {
    let changes = [
        ("America/New_York", 2026, 11, 1),
        ("America/New_York", 2026, 3, 8),
        ("Europe/Berlin", 2026, 10, 25),
        ("Europe/Berlin", 2026, 3, 29),
        ("Asia/Ho_Chi_Minh", 2026, 3, 8),
        ("Australia/Lord_Howe", 2026, 4, 5),
        ("Australia/Lord_Howe", 2026, 10, 4),
    ];
    for (name, year, month, day) in changes {
        let zone = TimeZone::get(name).unwrap();
        let start = at("UTC", year, month, day, 0, 0) - 24 * 60 * MINUTE;
        for (cron, step) in [
            ("*/30 * * * *", 30),
            ("*/5 * * * *", 5),
            ("* * * * *", 1),
            ("0 * * * *", 60),
        ] {
            let schedule = Schedule::parse(cron, name).unwrap();
            for quarter in 0..(48 * 4) {
                let after = start + quarter * 15 * MINUTE;
                let to = after + 97 * MINUTE;
                let wanted: Vec<i64> = (1..=97)
                    .map(|minute| after + minute * MINUTE)
                    .filter(|time| {
                        let time = Timestamp::from_millisecond(*time).unwrap();
                        zone.to_datetime(time).minute() % step == 0
                    })
                    .collect();
                let slots = schedule.slots(after, to);
                let found = slots.map_or((0, 0), |slots| (slots.count as usize, slots.last));
                let expected = wanted.last().map_or((0, 0), |last| (wanted.len(), *last));
                assert_eq!(found, expected, "{name} {cron} từ {after}");
            }
        }
    }
}

#[test]
fn a_fixed_hour_runs_exactly_once_on_the_day_the_clock_changes() {
    let zone = "America/New_York";
    let repeated = Schedule::parse("30 1 * * *", zone).unwrap();
    let found = every_slot(
        &repeated,
        at(zone, 2026, 10, 31, 0, 0),
        at(zone, 2026, 11, 2, 12, 0),
    );
    assert_eq!(
        shown(zone, &found),
        [
            "31/10 01:30 -04:00",
            "01/11 01:30 -04:00",
            "02/11 01:30 -05:00"
        ]
    );
    let missing = Schedule::parse("30 2 * * *", zone).unwrap();
    let found = every_slot(
        &missing,
        at(zone, 2026, 3, 7, 0, 0),
        at(zone, 2026, 3, 9, 12, 0),
    );
    assert_eq!(
        shown(zone, &found),
        [
            "07/03 02:30 -05:00",
            "08/03 03:00 -04:00",
            "09/03 02:30 -04:00"
        ]
    );
}

#[test]
fn month_ends_leap_years_and_names() {
    let zone = "Asia/Ho_Chi_Minh";
    let next = |cron: &str, from: i64, count: usize| {
        shown(
            zone,
            &Schedule::parse(cron, zone).unwrap().next(from, count),
        )
    };
    let days = |found: Vec<String>| -> Vec<String> {
        found.iter().map(|text| text[..5].to_owned()).collect()
    };
    let start = at(zone, 2027, 12, 31, 12, 0);
    assert_eq!(
        days(next("0 0 L * *", start, 3)),
        ["31/01", "29/02", "31/03"]
    );
    assert_eq!(days(next("0 0 29 feb *", start, 2)), ["29/02", "29/02"]);
    assert_eq!(
        days(next("0 0 31 * *", start, 3)),
        ["31/01", "31/03", "31/05"]
    );
    assert_eq!(
        next("0 8 * * mon-fri", at(zone, 2026, 12, 26, 9, 0), 2),
        ["28/12 08:00 +07:00", "29/12 08:00 +07:00"]
    );
    assert_eq!(days(next("@daily", start, 2)), ["01/01", "02/01"]);
    // Dò từ giữa một giây thì mốc vẫn tròn phút.
    assert_eq!(next("@hourly", start + 699, 1), next("@hourly", start, 1));
    assert_eq!(next("@hourly", start, 1), ["31/12 13:00 +07:00"]);
    assert_eq!(days(next("0 9 * * 7", start, 1)), ["02/01"]);
}

#[test]
fn a_wrong_field_is_named() {
    let why = |cron: &str| Schedule::parse(cron, "").unwrap_err().to_string();
    for (cron, place) in [
        ("60 * * * *", "ô thứ đầu là phút, chỉ từ 0 tới 59"),
        ("0 24 * * *", "ô thứ hai là giờ, chỉ từ 0 tới 23"),
        (
            "0 0 32 * *",
            "ô thứ ba là ngày trong tháng, chỉ từ 1 tới 31",
        ),
        ("0 0 1 13 *", "ô thứ tư là tháng, chỉ từ 1 tới 12"),
        ("0 0 * * 8", "ô thứ năm là thứ trong tuần, chỉ từ 0 tới 7"),
        ("*/0 * * * *", "ô thứ đầu là phút"),
        ("0 5-1 * * *", "ô thứ hai là giờ"),
        ("0 0 * foo *", "ô thứ tư là tháng"),
        ("0 0 ,1 * *", "ô thứ ba"),
    ] {
        assert!(why(cron).starts_with(place), "{cron}: {}", why(cron));
    }
    for (cron, count) in [("* * * * * *", 6), ("", 0), ("abc", 1), ("0 0 * *", 4)] {
        let error = Schedule::parse(cron, "").unwrap_err();
        assert_eq!(error, ScheduleError::Fields(count), "{cron}");
    }
    let zone = Schedule::parse("* * * * *", "Sao/Hoa").unwrap_err();
    assert_eq!(zone, ScheduleError::Zone("Sao/Hoa".into()));
    for cron in [
        "0 9 13 * 5",
        "0 0 1 * ?",
        "0 9 1 jan,jul *",
        "0 0 15W * *",
        "0 0 * * fri#2",
        "0 0 * * 5L",
    ] {
        assert!(Schedule::parse(cron, "").is_ok(), "{cron}");
    }
}

#[test]
fn a_date_that_never_comes_is_refused_right_away() {
    for cron in [
        "0 0 31 2 *",
        "0 0 30 feb *",
        "0 0 30-31 2 ?",
        "0 0 31W 2 *",
        "0 0 31 4,6,9,11 *",
        "0 0 31 2-12/7 *",
    ] {
        let error = Schedule::parse(cron, "UTC").unwrap_err();
        assert_eq!(error, ScheduleError::Never, "{cron}");
    }
    let start = at("UTC", 2026, 1, 1, 0, 0);
    for cron in [
        "0 0 29 2 *",
        "0 0 31 2 mon",
        "0 0 L 2 *",
        "0 0 31,1 2 *",
        "0 0 31 2-3 *",
        "0 0 31 */2 *",
        "0 0 31 2/3 *",
        "0 0 30 jan-feb *",
        "0 0 */31 2 *",
    ] {
        let schedule = Schedule::parse(cron, "UTC").unwrap();
        assert_eq!(schedule.next(start, 1).len(), 1, "{cron}");
    }
}

#[test]
fn a_long_absence_counts_up_to_a_limit_and_still_finds_the_latest() {
    let schedule = Schedule::parse("* * * * *", "UTC").unwrap();
    let now = at("UTC", 2026, 6, 1, 12, 0) + 30_000;
    let month = 30 * 24 * 60 * MINUTE;
    let slots = schedule.slots(now - month, now).unwrap();
    assert_eq!((slots.count, slots.last), (MOST_SLOTS, now - 30_000));
}

/// Vancouver giữ giờ mùa hè quanh năm từ mùa đông 2026. Bảng múi giờ cũ thì chạy trễ một giờ.
#[test]
fn time_zone_rules_are_up_to_date() {
    let zone = "America/Vancouver";
    let nine = Schedule::parse("0 9 * * *", zone).unwrap();
    let from = Timestamp::from_second(1_798_426_800)
        .unwrap()
        .as_millisecond();
    assert_eq!(shown(zone, &nine.next(from, 1)), ["28/12 09:00 -07:00"]);
}
