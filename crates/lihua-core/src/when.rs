//! Times people name, in English and in Chinese: "tomorrow", "fri 3pm",
//! "3d 15:00", "2026-03-04 14:30", "明天下午三点", "两小时后".

use jiff::{
    Span, Timestamp, ToSpan, ZonedDateTime,
    civil::{Date, DateTime, Time, Weekday, time},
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

/// Reads a time to bring mail back or send it at, after `now`, in this
/// machine's time zone. A day without a time means its morning.
pub fn parse(text: &str, now: i64) -> Result<i64> {
    let zone = TimeZone::system();
    let now = Timestamp::from_millisecond(now).map_err(bad_time)?.to_zoned_datetime(zone);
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
    let mut part: Option<Part> = None;
    let mut clock: Option<(i64, i64)> = None;
    let mut ahead: Option<Span> = None;
    let mut next_week = false;

    let text = in_english(text);
    let mut words = text.split([' ', ',']).filter(|word| !word.is_empty());
    while let Some(word) = words.next() {
        let digits = word.find(|c: char| !c.is_ascii_digit()).unwrap_or(word.len());
        let (number, rest) = word.split_at(digits);
        if let Ok(number) = number.parse::<i64>() {
            match if rest.is_empty() { words.next()? } else { rest } {
                "m" | "min" | "mins" | "minute" | "minutes" => ahead = Some(Span::new().try_minutes(number).ok()?),
                "h" | "hr" | "hour" | "hours" => ahead = Some(Span::new().try_hours(number).ok()?),
                "d" | "day" | "days" => date = Some(today.checked_add(Span::new().try_days(number).ok()?).ok()?),
                "w" | "week" | "weeks" => date = Some(today.checked_add(Span::new().try_weeks(number).ok()?).ok()?),
                "st" | "nd" | "rd" | "th" => date = Some(day_of_month(today, number)?),
                "am" => clock = Some((number % 12, 0)),
                "pm" => clock = Some((number % 12 + 12, 0)),
                rest if rest.starts_with(':') => clock = Some(time_of_day(number, &rest[1..])?),
                _ => date = Some(calendar(today, word)?),
            }
            continue;
        }
        match word {
            "at" | "in" | "on" | "the" | "later" => {}
            "today" => date = Some(today),
            "tonight" => (date, part) = (Some(today), Some(Part::Evening)),
            "tomorrow" => date = Some(today.tomorrow().ok()?),
            "weekend" => date = Some(first(today, Weekday::Saturday)?),
            "morning" => part = Some(Part::Morning),
            "noon" => part = Some(Part::Noon),
            "afternoon" => part = Some(Part::Afternoon),
            "evening" | "night" => part = Some(Part::Evening),
            "am" if clock.is_some() => part = Some(Part::Morning),
            "pm" if clock.is_some() => part = Some(Part::Afternoon),
            "next" => next_week = true,
            "week" if next_week => date = Some(first(today, Weekday::Monday)?),
            _ => {
                let from = if next_week { first(today, Weekday::Monday)?.yesterday().ok()? } else { today };
                date = Some(first(from, weekday(word)?)?);
            }
        }
    }

    if let Some(ahead) = ahead {
        return if date.is_none() && clock.is_none() { now.checked_add(ahead).ok() } else { None };
    }
    if date.is_none() && clock.is_none() && part.is_none() {
        return None;
    }
    let (hour, minute) = match clock {
        // "3 in the afternoon", "8 in the evening", "1 at noon", and midnight.
        Some((hour, minute)) => match part {
            Some(Part::Afternoon | Part::Evening) if hour < 12 => (hour + 12, minute),
            Some(Part::Noon) if hour < 6 => (hour + 12, minute),
            Some(Part::Evening) if hour == 12 => (24, minute),
            _ => (hour, minute),
        },
        None => (part.unwrap_or(Part::Morning) as i64, 0),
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

fn time_of_day(hour: i64, rest: &str) -> Option<(i64, i64)> {
    let (minute, hour) = match rest {
        _ if rest.ends_with("am") => (&rest[..rest.len() - 2], hour % 12),
        _ if rest.ends_with("pm") => (&rest[..rest.len() - 2], hour % 12 + 12),
        _ => (rest, hour),
    };
    let minute = if minute.is_empty() { 0 } else { minute.parse().ok()? };
    Time::new(hour.try_into().ok()?, i8::try_from(minute).ok()?, 0, 0).ok().map(|_| (hour, minute))
}

/// "2027-01-08", or "1-8" and "1/8" for the next eighth of January.
fn calendar(today: Date, text: &str) -> Option<Date> {
    let text = text.replace('/', "-");
    let numbers: Vec<i16> = text.split('-').map(|n| n.trim_end_matches("th").parse().ok()).collect::<Option<_>>()?;
    match numbers[..] {
        [year, month, day] => Date::new(year, month.try_into().ok()?, day.try_into().ok()?).ok(),
        [month, day] => {
            let (month, day) = (month.try_into().ok()?, day.try_into().ok()?);
            let this_year = Date::new(today.year(), month, day).ok()?;
            if this_year < today { Date::new(today.year() + 1, month, day).ok() } else { Some(this_year) }
        }
        _ => None,
    }
}

/// The next eighth of a month.
fn day_of_month(today: Date, day: i64) -> Option<Date> {
    let day = i8::try_from(day).ok()?;
    let this_month = today.with().day(day).build().ok()?;
    if this_month < today { this_month.checked_add(1.month()).ok() } else { Some(this_month) }
}

fn weekday(text: &str) -> Option<Weekday> {
    Some(match text.get(..3)? {
        "mon" => Weekday::Monday,
        "tue" => Weekday::Tuesday,
        "wed" => Weekday::Wednesday,
        "thu" => Weekday::Thursday,
        "fri" => Weekday::Friday,
        "sat" => Weekday::Saturday,
        "sun" => Weekday::Sunday,
        _ => return None,
    })
}

/// Chinese words for times in English ones, those that hold others first.
const CHINESE: &[(&str, &str)] = &[
    ("大后天", " 3 days "),
    ("后天", " 2 days "),
    ("明天", " tomorrow "),
    ("明早", " tomorrow morning "),
    ("明晚", " tomorrow evening "),
    ("今天", " today "),
    ("今晚", " tonight "),
    ("星期", "周"),
    ("礼拜", "周"),
    ("周末", " weekend "),
    ("下个周", " next 周"),
    ("下周", " next 周"),
    ("周1", " monday "),
    ("周2", " tuesday "),
    ("周3", " wednesday "),
    ("周4", " thursday "),
    ("周5", " friday "),
    ("周6", " saturday "),
    ("周日", " sunday "),
    ("周天", " sunday "),
    ("早上", " morning "),
    ("上午", " morning "),
    ("中午", " noon "),
    ("下午", " afternoon "),
    ("傍晚", " evening "),
    ("晚上", " evening "),
    ("点半", ":30 "),
    ("点钟", ": "),
    ("点", ":"),
    ("半个", "半"),
    ("个", ""),
    ("半小时", " 30 minutes "),
    ("小时", " hours "),
    ("分钟", " minutes "),
    ("分", " "),
    ("天", " days "),
    ("周", " weeks "),
    ("年", "-"),
    ("月", "-"),
    ("日", "th "),
    ("号", "th "),
    ("以后", ""),
    ("之后", ""),
    ("后", ""),
    ("：", ":"),
    ("，", " "),
    ("的", " "),
];

fn in_english(text: &str) -> String {
    let mut out = String::new();
    let mut number = None;
    for c in text.chars() {
        let digit = "零一二三四五六七八九".chars().position(|d| d == c).or((c == '两').then_some(2));
        number = match (number, digit) {
            // 十二, 二十, 二十一
            (number, None) if c == '十' => Some(number.unwrap_or(1) * 10),
            (number, Some(digit)) => Some(number.unwrap_or(0) + digit),
            (Some(number), None) => {
                out += &format!("{number}{c}");
                None
            }
            (None, None) => {
                out.push(c);
                None
            }
        };
    }
    out += &number.map(|n| n.to_string()).unwrap_or_default();
    let english = CHINESE.iter().fold(out, |text, (chinese, english)| text.replace(chinese, english));
    english.replace("next  weeks", "next week")
}

fn bad_time(error: jiff::Error) -> Error {
    Error::Refused(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_times_people_name() {
        // A Thursday.
        let now = "2026-12-24T15:30[Asia/Shanghai]".parse::<ZonedDateTime>().unwrap();
        let read = |text| read(text, &now).map(|at| at.datetime().to_string());
        let is = |text, expected: &str| assert_eq!(read(text).as_deref(), Some(expected), "{text}");
        is("tomorrow", "2026-12-25T09:00:00");
        is("tonight", "2026-12-24T19:00:00");
        is("weekend", "2026-12-26T09:00:00");
        is("thursday", "2026-12-31T09:00:00");
        is("mon 14:00", "2026-12-28T14:00:00");
        is("next week", "2026-12-28T09:00:00");
        is("next fri 3pm", "2027-01-01T15:00:00");
        is("tomorrow at 3:30 pm", "2026-12-25T15:30:00");
        is("3d", "2026-12-27T09:00:00");
        is("3d 15:00", "2026-12-27T15:00:00");
        is("in 2 hours", "2026-12-24T17:30:00");
        is("2h", "2026-12-24T17:30:00");
        is("9:00", "2026-12-25T09:00:00");
        is("18:00", "2026-12-24T18:00:00");
        is("1/8", "2027-01-08T09:00:00");
        is("2027-01-04", "2027-01-04T09:00:00");
        is("2027-01-04 08:15", "2027-01-04T08:15:00");
        is("2027-01-04t08:15:00z", "2027-01-04T16:15:00");
        for text in ["someday", "3", "", "tomorrow 25:00", "2h tomorrow"] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn reads_them_in_chinese() {
        let now = "2026-12-24T15:30[Asia/Shanghai]".parse::<ZonedDateTime>().unwrap();
        let read = |text| read(text, &now).map(|at| at.datetime().to_string());
        let is = |text, expected: &str| assert_eq!(read(text).as_deref(), Some(expected), "{text}");
        is("明天", "2026-12-25T09:00:00");
        is("明天下午三点", "2026-12-25T15:00:00");
        is("明晚八点半", "2026-12-25T20:30:00");
        is("后天中午", "2026-12-26T12:00:00");
        is("大后天", "2026-12-27T09:00:00");
        is("周五", "2026-12-25T09:00:00");
        is("周五 15:00", "2026-12-25T15:00:00");
        is("下周", "2026-12-28T09:00:00");
        is("下周三上午10点", "2026-12-30T10:00:00");
        is("星期天晚上", "2026-12-27T19:00:00");
        is("3天后", "2026-12-27T09:00:00");
        is("十天后", "2027-01-03T09:00:00");
        is("两周后", "2027-01-07T09:00:00");
        is("两小时后", "2026-12-24T17:30:00");
        is("半小时后", "2026-12-24T16:00:00");
        is("二十五分钟后", "2026-12-24T15:55:00");
        is("1月8日", "2027-01-08T09:00:00");
        is("28号下午2点15分", "2026-12-28T14:15:00");
        is("晚上十二点", "2026-12-25T00:00:00");
        assert_eq!(read("改天"), None);
    }
}
