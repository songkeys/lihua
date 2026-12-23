//! Times people name: "tomorrow", "monday 9:00", "2026-03-04 14:30".

use jiff::{
    Timestamp, ToSpan, ZonedDateTime,
    civil::{Date, DateTime, Time, Weekday},
    tz::TimeZone,
};

use crate::{Error, Result};

/// When Later brings mail back in the morning.
const MORNING: Time = jiff::civil::time(9, 0, 0, 0);
const EVENING: Time = jiff::civil::time(19, 0, 0, 0);

/// Reads a time to bring mail back or send it at, after `now`, in this
/// machine's time zone. A day without a time means its morning.
pub fn parse(text: &str, now: i64) -> Result<i64> {
    let zone = TimeZone::system();
    let now = Timestamp::from_millisecond(now).map_err(bad_time)?.to_zoned_datetime(zone);
    let at = read(&text.trim().to_lowercase(), &now).ok_or_else(|| {
        Error::Refused(format!(
            "cannot read {text:?} as a time; try \"tomorrow\", \"monday 9:00\", \"3d\" or \"2026-03-04 14:30\""
        ))
    })?;
    if at <= now {
        return Err(Error::Refused(format!("{text:?} has already passed")));
    }
    Ok(at.timestamp().as_millisecond())
}

fn read(text: &str, now: &ZonedDateTime) -> Option<ZonedDateTime> {
    if let Ok(at) = text.to_uppercase().parse::<Timestamp>() {
        return Some(at.to_zoned_datetime(now.time_zone().clone()));
    }
    if let Some((number, unit)) = text.split_at_checked(text.len().checked_sub(1)?)
        && let Ok(number) = number.trim().parse::<i32>()
        && number > 0
    {
        return match unit {
            "m" => now.checked_add(number.minutes()).ok(),
            "h" => now.checked_add(number.hours()).ok(),
            "d" => at(now, now.date().checked_add(number.days()).ok()?, MORNING),
            "w" => at(now, now.date().checked_add(number.weeks()).ok()?, MORNING),
            _ => None,
        };
    }
    if let Ok(date_time) = text.to_uppercase().replace(' ', "T").parse::<DateTime>()
        && text.contains(':')
    {
        return date_time.to_zoned_datetime(now.time_zone().clone()).ok();
    }
    let (day, time) = match text.split_once(' ') {
        Some((day, time)) => (day, Some(clock(time)?)),
        None => (text, None),
    };
    if let (Some(time), None) = (clock(day), time) {
        let today = at(now, now.date(), time)?;
        return if today > *now { Some(today) } else { at(now, now.date().tomorrow().ok()?, time) };
    }
    let date = match day {
        "today" => now.date(),
        "tonight" => return at(now, now.date(), time.unwrap_or(EVENING)),
        "tomorrow" => now.date().tomorrow().ok()?,
        "weekend" => next(now.date(), Weekday::Saturday)?,
        _ => match weekday(day) {
            Some(weekday) => next(now.date(), weekday)?,
            None => day.replace('/', "-").parse().ok()?,
        },
    };
    at(now, date, time.unwrap_or(MORNING))
}

fn at(now: &ZonedDateTime, date: Date, time: Time) -> Option<ZonedDateTime> {
    date.to_datetime(time).to_zoned_datetime(now.time_zone().clone()).ok()
}

/// The first `weekday` after `from`.
fn next(from: Date, weekday: Weekday) -> Option<Date> {
    from.nth_weekday(1, weekday).ok()
}

fn clock(text: &str) -> Option<Time> {
    let (hour, minute) = text.split_once(':')?;
    Time::new(hour.parse().ok()?, minute.parse().ok()?, 0, 0).ok()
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
        is("3d", "2026-12-27T09:00:00");
        is("2h", "2026-12-24T17:30:00");
        is("9:00", "2026-12-25T09:00:00");
        is("18:00", "2026-12-24T18:00:00");
        is("2027-01-04", "2027-01-04T09:00:00");
        is("2027-01-04 08:15", "2027-01-04T08:15:00");
        is("2027-01-04t08:15:00z", "2027-01-04T16:15:00");
        assert_eq!(read("someday"), None);
    }
}
