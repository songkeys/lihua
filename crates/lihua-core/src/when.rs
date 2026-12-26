//! Times people name, in English and in Chinese: "tomorrow", "fri 3pm",
//! "3d 15:00", "jan 8", "2026-03-04 14:30", "明天下午三点", "两小时后".

use jiff::{
    Span, Timestamp, ToSpan, ZonedDateTime,
    civil::{Date, DateTime, Weekday, time},
    tz::TimeZone,
};

use crate::{Error, Result};

/// The hour a part of the day stands for when none is named.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Morning = 9,
    Noon = 12,
    Afternoon = 15,
    Evening = 19,
}

/// Reads a time to bring mail back or send it at, after `now`, in the time zone
/// of the user. A day without a time means its morning.
pub fn parse(text: &str, now: i64, zone: &TimeZone) -> Result<i64> {
    let now = Timestamp::from_millisecond(now).map_err(bad_time)?.to_zoned_datetime(zone.clone());
    let at = read(&text.trim().to_lowercase(), &now).ok_or_else(|| {
        Error::Refused(format!(
            "cannot read {text:?} as a time; try \"tomorrow\", \"fri 15:00\", \"3d\" or \"2026-03-04 14:30\""
        ))
    })?;
    if at <= now {
        return Err(Error::Refused(format!("{text:?} has already passed")));
    }
    Ok(at.timestamp().as_millisecond())
}

fn read(text: &str, now: &ZonedDateTime) -> Option<ZonedDateTime> {
    let zone = now.time_zone();
    if let Ok(at) = text.to_uppercase().parse::<Timestamp>() {
        return Some(at.to_zoned_datetime(zone.clone()));
    }
    if text.contains(':')
        && let Ok(at) = text.to_uppercase().replace(' ', "T").parse::<DateTime>()
    {
        return at.to_zoned_datetime(zone.clone()).ok();
    }

    let today = now.date();
    let mut date: Option<Date> = None;
    let mut weekday: Option<Weekday> = None;
    let (mut year, mut month, mut day) = (None, None, None);
    let mut next = false;
    let mut ahead = String::new();
    let mut part: Option<Part> = None;
    let mut clock: Option<(i64, i64)> = None;
    let mut bare = false;

    let text = plain(text);
    let mut words = text.split([' ', ',']).filter(|word| !word.is_empty()).peekable();
    while let Some(word) = words.next() {
        if let Some(count) = number(word) {
            match words.peek().copied().unwrap_or_default() {
                "分" => clock = Some(time_of_day(clock?.0, count)?),
                "年" => year = Some(count),
                "月" => month = Some(count),
                "日" | "号" | "st" | "nd" | "rd" | "th" => day = Some(count),
                unit if format!("1 {unit}").parse::<Span>().is_ok() => ahead += &format!("{count} {unit} "),
                "am" | "pm" => {
                    clock = Some(time_of_day(count, 0)?);
                    continue;
                }
                // By itself it is a year, or a day once a month is named.
                _ if count > 999 => {
                    year = Some(count);
                    continue;
                }
                _ if day.is_none() => {
                    (day, bare) = (Some(count), true);
                    continue;
                }
                _ => return None,
            }
            words.next();
            continue;
        }
        if let Some((hour, minute)) = word.split_once(':') {
            clock = Some(time_of_day(number(hour)?, if minute.is_empty() { 0 } else { number(minute)? })?);
            // Who writes 03:00 means the night.
            part = part.or(hour.starts_with('0').then_some(Part::Morning));
            continue;
        }
        match word {
            "in" | "on" | "the" | "of" | "this" | "later" | "from" | "now" | "分" => {}
            "at" => {
                if let Some(hour) = words.next_if(|word| number(word).is_some()) {
                    clock = Some(time_of_day(number(hour)?, 0)?);
                }
            }
            "today" => date = Some(today),
            "tonight" => (date, part) = (Some(today), Some(Part::Evening)),
            "tomorrow" => date = Some(today.tomorrow().ok()?),
            "morning" => part = Some(Part::Morning),
            "noon" => part = Some(Part::Noon),
            "afternoon" => part = Some(Part::Afternoon),
            "evening" | "night" => part = Some(Part::Evening),
            "am" => (clock, part) = (clock.map(|(hour, minute)| (hour % 12, minute)), Some(Part::Morning)),
            "pm" => (clock, part) = (clock.map(|(hour, minute)| (hour % 12 + 12, minute)), Some(Part::Afternoon)),
            "next" => next = true,
            "week" | "weeks" if next => weekday = weekday.or(Some(Weekday::Monday)),
            "month" if next => {
                let first = today.first_of_month().checked_add(1.month()).ok()?;
                (year, month, next) = (Some(first.year().into()), Some(first.month().into()), false);
            }
            "weekend" => weekday = Some(Weekday::Saturday),
            _ if let Some(at) = named(WEEKDAYS, word) => weekday = Weekday::from_monday_zero_offset(at as i8).ok(),
            _ if let Some(at) = named(MONTHS, word) => month = Some(at as i64 + 1),
            // 2027-01-08, and 1-8 or 1/8.
            _ => {
                let numbers: Vec<i64> = word.split(['-', '/']).map(number).collect::<Option<_>>()?;
                match numbers[..] {
                    [y, m, d] => (year, month, day) = (Some(y), Some(m), Some(d)),
                    [m, d] => (month, day) = (Some(m), Some(d)),
                    _ => return None,
                }
            }
        }
    }

    let other = date.is_some() || weekday.is_some() || month.is_some() || day.is_some() || next;
    let date = if !ahead.is_empty() {
        let ahead: Span = ahead.parse().ok()?;
        // "In 2 hours" counts from this moment, "in 3 days" from today.
        let exact = ahead.get_hours() != 0 || ahead.get_minutes() != 0;
        if other || exact && (clock.is_some() || part.is_some()) {
            return None;
        }
        if exact {
            return now.checked_add(ahead).ok();
        }
        Some(today.checked_add(ahead).ok()?)
    } else if bare && month.is_none() {
        return None;
    } else if month.is_some() || day.is_some() {
        Some(day_named(today, year, month, day.unwrap_or(1))?)
    } else if let Some(weekday) = weekday {
        let from = if next { first(today, Weekday::Monday)?.yesterday().ok()? } else { today };
        Some(first(from, weekday)?)
    } else if next {
        return None;
    } else {
        date
    };
    if date.is_none() && clock.is_none() && part.is_none() {
        return None;
    }

    let (hour, minute) = match (clock, part) {
        (None, part) => (part.unwrap_or(Part::Morning) as i64, 0),
        // "3 in the afternoon", "8 in the evening", "1 at noon", and midnight.
        (Some((hour, minute)), Some(Part::Afternoon | Part::Evening)) if hour < 12 => (hour + 12, minute),
        (Some((hour, minute)), Some(Part::Noon)) if hour < 6 => (hour + 12, minute),
        (Some((12, minute)), Some(Part::Evening)) => (24, minute),
        // Who only says three does not mean the night.
        (Some((hour @ 1..6, minute)), None) => (hour + 12, minute),
        (Some(clock), _) => clock,
    };
    let on = |date: Date| {
        let midnight = date.to_datetime(time(0, 0, 0, 0));
        midnight.checked_add(hour.hours().minutes(minute)).ok()?.to_zoned_datetime(zone.clone()).ok()
    };
    match date {
        Some(date) => on(date),
        // An hour alone is the next time the clock shows it.
        None => on(today).filter(|at| at > now).or_else(|| on(today.tomorrow().ok()?)),
    }
}

/// The first `weekday` after `from`.
fn first(from: Date, weekday: Weekday) -> Option<Date> {
    from.nth_weekday(1, weekday).ok()
}

/// The date with this `day`, in this `month` and `year`. The next one there is, of what is not named.
fn day_named(today: Date, year: Option<i64>, month: Option<i64>, day: i64) -> Option<Date> {
    let day = i8::try_from(day).ok()?;
    if let Some(year) = year {
        return Date::new(year.try_into().ok()?, month?.try_into().ok()?, day).ok();
    }
    (0..48)
        .filter_map(|months| today.first_of_month().checked_add(months.months()).ok())
        .filter(|first| month.is_none_or(|month| month == i64::from(first.month())))
        .filter_map(|first| first.with().day(day).build().ok())
        .find(|date| *date >= today)
}

fn time_of_day(hour: i64, minute: i64) -> Option<(i64, i64)> {
    ((0..24).contains(&hour) && (0..60).contains(&minute)).then_some((hour, minute))
}

const NUMBERS: &str = "a two three four five six seven eight nine ten";
const WEEKDAYS: &str = "monday tuesday wednesday thursday friday saturday sunday";
const MONTHS: &str = "january february march april may june july august september october november december";

fn number(word: &str) -> Option<i64> {
    match word {
        "an" | "one" => Some(1),
        _ => NUMBERS.split(' ').position(|number| number == word).map(|at| at as i64 + 1).or_else(|| word.parse().ok()),
    }
}

/// Which of `names` a word is, written out or cut short: "wed", "sept".
fn named(names: &str, word: &str) -> Option<usize> {
    (word.len() > 2).then(|| names.split(' ').position(|name| name.starts_with(word)))?
}

/// What is said in Chinese or in several words, in the words that are read. Those that hold others come first.
const PLAIN: &[(&str, &str)] = &[
    ("day after tomorrow", " 2 days "),
    ("half an hour", " 30 minutes "),
    ("大后天", " 3 days "),
    ("后天", " 2 days "),
    ("明天", " tomorrow "),
    ("明早", " tomorrow morning "),
    ("明晚", " tomorrow evening "),
    ("今天", " today "),
    ("今晚", " tonight "),
    ("星期", "周"),
    ("礼拜", "周"),
    ("这个周", "周"),
    ("这周", "周"),
    ("本周", "周"),
    ("下个", "下"),
    ("下周", " next 周"),
    ("下月", " next month "),
    ("周末", " weekend "),
    ("周一", " monday "),
    ("周1", " monday "),
    ("周二", " tuesday "),
    ("周2", " tuesday "),
    ("周三", " wednesday "),
    ("周3", " wednesday "),
    ("周四", " thursday "),
    ("周4", " thursday "),
    ("周五", " friday "),
    ("周5", " friday "),
    ("周六", " saturday "),
    ("周6", " saturday "),
    ("周日", " sunday "),
    ("周天", " sunday "),
    ("早上", " morning "),
    ("上午", " morning "),
    ("早", " morning "),
    ("中午", " noon "),
    ("下午", " afternoon "),
    ("傍晚", " evening "),
    ("晚上", " evening "),
    ("晚", " evening "),
    (" 点", "点"),
    ("点半", ":30 "),
    ("点钟", ": "),
    ("点", ":"),
    ("个半小时", " hours 30 minutes "),
    ("半个", "半"),
    ("个月", " months "),
    ("个", ""),
    ("半小时", " 30 minutes "),
    ("小时", " hours "),
    ("分钟", " minutes "),
    ("天", " days "),
    ("周", " weeks "),
    ("过", ""),
    ("以后", ""),
    ("之后", ""),
    ("后", ""),
    ("：", ":"),
    ("，", " "),
    ("的", " "),
];

/// `text` in plain words, with digits for the Chinese numbers, and every number apart from what it counts.
fn plain(text: &str) -> String {
    let text = PLAIN.iter().fold(text.to_owned(), |text, (said, plain)| text.replace(said, plain));
    let mut out = String::new();
    let mut put = |c: char| {
        let before = out.chars().next_back().unwrap_or(' ');
        if before.is_ascii_digit() && c.is_alphabetic() || before.is_alphabetic() && c.is_ascii_digit() {
            out.push(' ');
        }
        out.push(c);
    };
    let mut number: Option<usize> = None;
    for c in text.chars().chain([' ']) {
        let digit = "零一二三四五六七八九".chars().position(|d| d == c).or((c == '两').then_some(2));
        number = match (number, digit) {
            // 十二, 二十, 二十一
            (number, None) if c == '十' => Some(number.unwrap_or(1) * 10),
            (number, Some(digit)) => Some(number.unwrap_or(0) + digit),
            (number, None) => {
                number.map(|number| number.to_string()).unwrap_or_default().chars().for_each(&mut put);
                put(c);
                None
            }
        };
    }
    out
}

fn bad_time(error: jiff::Error) -> Error {
    Error::Refused(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is read of `text` on a Thursday afternoon, unless told otherwise.
    fn at(now: &str, text: &str) -> String {
        let now = format!("{now}[Asia/Shanghai]").parse::<ZonedDateTime>().unwrap();
        read(text, &now).map(|at| at.strftime("%Y-%m-%d %H:%M").to_string()).unwrap_or_default()
    }

    fn reads(times: &[(&str, &str)]) {
        for (text, expected) in times {
            assert_eq!(at("2026-12-24T15:30", text), *expected, "{text}");
        }
    }

    #[test]
    fn reads_the_times_people_name() {
        reads(&[
            ("tomorrow", "2026-12-25 09:00"),
            ("tonight", "2026-12-24 19:00"),
            ("weekend", "2026-12-26 09:00"),
            ("next weekend", "2027-01-02 09:00"),
            ("thursday", "2026-12-31 09:00"),
            ("mon 14:00", "2026-12-28 14:00"),
            ("next week", "2026-12-28 09:00"),
            ("next fri 3pm", "2027-01-01 15:00"),
            ("friday next week", "2027-01-01 09:00"),
            ("next month", "2027-01-01 09:00"),
            ("tomorrow at 3:30 pm", "2026-12-25 15:30"),
            ("tomorrow at 9", "2026-12-25 09:00"),
            ("12:30 am", "2026-12-25 00:30"),
            ("3d", "2026-12-27 09:00"),
            ("3d 15:00", "2026-12-27 15:00"),
            ("in 2 hours", "2026-12-24 17:30"),
            ("in an hour", "2026-12-24 16:30"),
            ("1h30m", "2026-12-24 17:00"),
            ("2 weeks 3 days", "2027-01-10 09:00"),
            ("two days from now", "2026-12-26 09:00"),
            ("1 month", "2027-01-24 09:00"),
            ("9:00", "2026-12-25 09:00"),
            ("18:00", "2026-12-24 18:00"),
            ("1/8", "2027-01-08 09:00"),
            ("fri, jan 8", "2027-01-08 09:00"),
            ("8 january 2027 3pm", "2027-01-08 15:00"),
            ("dec 31st", "2026-12-31 09:00"),
            ("2027-01-04", "2027-01-04 09:00"),
            ("2027-01-04 08:15", "2027-01-04 08:15"),
            ("2027-01-04t08:15:00z", "2027-01-04 16:15"),
        ]);
        for text in ["someday", "sunset", "next", "3", "tomorrow 3", "", "tomorrow 25:00", "2h tomorrow"] {
            assert_eq!(at("2026-12-24T15:30", text), "", "{text}");
        }
    }

    #[test]
    fn reads_them_in_chinese() {
        reads(&[
            ("明天", "2026-12-25 09:00"),
            ("明天下午三点", "2026-12-25 15:00"),
            ("明晚八点半", "2026-12-25 20:30"),
            ("后天中午", "2026-12-26 12:00"),
            ("大后天", "2026-12-27 09:00"),
            ("周五", "2026-12-25 09:00"),
            ("周五 15:00", "2026-12-25 15:00"),
            ("周五 9 点", "2026-12-25 09:00"),
            ("周五十点", "2026-12-25 10:00"),
            ("周5晚8点", "2026-12-25 20:00"),
            ("这周五", "2026-12-25 09:00"),
            ("本周五", "2026-12-25 09:00"),
            ("这个星期天", "2026-12-27 09:00"),
            ("这周末", "2026-12-26 09:00"),
            ("本周末", "2026-12-26 09:00"),
            ("下周", "2026-12-28 09:00"),
            ("下个周末", "2027-01-02 09:00"),
            ("下周三上午10点", "2026-12-30 10:00"),
            ("星期天晚上", "2026-12-27 19:00"),
            ("下个月", "2027-01-01 09:00"),
            ("下个月五号", "2027-01-05 09:00"),
            ("3天后", "2026-12-27 09:00"),
            ("十天后", "2027-01-03 09:00"),
            ("两周后", "2027-01-07 09:00"),
            ("两小时后", "2026-12-24 17:30"),
            ("一个半小时后", "2026-12-24 17:00"),
            ("1小时20分钟后", "2026-12-24 16:50"),
            ("半小时后", "2026-12-24 16:00"),
            ("二十五分钟后", "2026-12-24 15:55"),
            ("1月8日", "2027-01-08 09:00"),
            ("2027 年 1 月 8 日 10 点 05 分", "2027-01-08 10:05"),
            ("28号下午2点15分", "2026-12-28 14:15"),
            ("晚上十二点", "2026-12-25 00:00"),
            ("改天", ""),
        ]);
    }

    #[test]
    fn takes_three_for_the_afternoon_unless_it_is_written_as_the_night() {
        reads(&[
            ("明天3点", "2026-12-25 15:00"),
            ("fri at 3", "2026-12-25 15:00"),
            ("明天早上3点", "2026-12-25 03:00"),
            ("fri 3am", "2026-12-25 03:00"),
            ("fri 03:00", "2026-12-25 03:00"),
        ]);
    }

    #[test]
    fn finds_the_next_month_that_has_such_a_day() {
        assert_eq!(at("2026-01-31T10:00", "30th"), "2026-03-30 09:00");
        assert_eq!(at("2026-11-20T10:00", "31号"), "2026-12-31 09:00");
        assert_eq!(at("2026-12-24T10:00", "feb 29"), "2028-02-29 09:00");
    }
}
