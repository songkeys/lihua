//! Reads and writes the calendar file in a letter that asks somebody to a
//! meeting, moves it, calls it off or answers (RFC 5545, 5546).

use calcard::{
    common::{PartialDateTime, timezone::Tz},
    icalendar::{
        ICalendar, ICalendarComponent, ICalendarComponentType, ICalendarEntry, ICalendarFrequency, ICalendarMethod,
        ICalendarParameter, ICalendarParameterName as Parameter, ICalendarParameterValue, ICalendarParticipationRole,
        ICalendarParticipationStatus as Status, ICalendarProperty as Property, ICalendarRecurrenceRule,
        ICalendarStatus, ICalendarUserTypes, ICalendarValue, ICalendarValueType, timezone::TzResolver,
    },
};
use jiff::{Timestamp, tz::TimeZone};
use linkify::{LinkFinder, LinkKind};
use url::Url;

use crate::{Answer, Every, Guest, Meeting, Method, Person, Repeats, body::Document, mime};

const DAY: i64 = 24 * 3_600_000;

/// How many of a series are worked out from its beginning: every day of ten
/// years. And how many are kept of those that come after the letter.
const REACH: usize = 3_650;
const KEPT: usize = 100;

/// How the files begin of the calendar that writes the letters around them
/// itself. Those of others have the words of the organizer in them.
const FORMS: &str = "-//Google Inc//Google Calendar";

/// Where people meet from afar.
const ROOMS: [&str; 10] = [
    "dingtalk.com",
    "meet.google.com",
    "meeting.tencent.com",
    "teams.live.com",
    "teams.microsoft.com",
    "vc.feishu.cn",
    "vc.larksuite.com",
    "webex.com",
    "whereby.com",
    "zoom.us",
];

impl Meeting {
    /// When the one began that ends at `now`: all up to then are over. A whole
    /// day ends at midnight in `zone`, and is kept as if that were UTC.
    pub fn over(&self, now: i64, zone: &TimeZone) -> i64 {
        let ahead = Timestamp::from_millisecond(now).map_or(0, |at| i64::from(zone.to_offset(at).seconds()) * 1000);
        now + if self.all_day { ahead } else { 0 } - (self.end - self.start)
    }

    /// The same at `now`: without the dates of a series that are over, and
    /// with those of a week at most.
    pub(crate) fn at(mut self, now: i64, zone: &TimeZone) -> Meeting {
        let over = self.over(now, zone);
        if let Some(Repeats { dates, until, rule, .. }) = &mut self.repeats {
            let (last, rule) = (dates.last().copied(), std::mem::take(rule));
            // It goes on after those that were kept.
            if last <= Some(over)
                && last != *until
                && let Ok(calendar) = ICalendar::parse(&rule)
            {
                *dates = all_dates(&calendar);
            }
            *dates = next(dates, over + 1, 7);
        }
        self
    }
}

/// The meeting that `file`, in a letter from `date`, is about, if it asks,
/// cancels or answers. One that only tells of something, such as a ticket, is
/// a file to open.
pub(crate) fn read(file: &str, date: i64) -> Option<Meeting> {
    let calendar = ICalendar::parse(file).ok()?;
    let events = || calendar.components.iter().filter(|it| it.component_type.is_event());
    // A series may bring along those of it that are different.
    let event = events().find(|it| !it.has_property(&Property::RecurrenceId)).or_else(|| events().next())?;
    let head = calendar.components.first()?;
    let method = match head.property(&Property::Method)?.values.first()? {
        ICalendarValue::Method(ICalendarMethod::Request) if event.status() == Some(&ICalendarStatus::Cancelled) => {
            Method::Cancel
        }
        ICalendarValue::Method(ICalendarMethod::Request) => Method::Request,
        ICalendarValue::Method(ICalendarMethod::Cancel) => Method::Cancel,
        ICalendarValue::Method(ICalendarMethod::Reply) => Method::Reply,
        _ => return None,
    };
    let zones = calendar.build_tz_resolver().with_default(Tz::UTC);

    let (start, all_day) = time(event.property(&Property::Dtstart)?, &zones)?;
    let lasts = event.property(&Property::Duration).and_then(|it| match it.values.first()? {
        ICalendarValue::Duration(duration) => Some(duration.as_seconds() * 1000),
        _ => None,
    });
    let end = event.property(&Property::Dtend).and_then(|it| time(it, &zones)).map(|(end, _)| end);
    let end = end.or(lasts.map(|it| start + it)).unwrap_or(if all_day { start + DAY } else { start }).max(start);

    let text = |name| event.property(&name).and_then(|it| it.values.first()?.as_text()).unwrap_or_default().trim();
    let notes = notes(text(Property::Description));
    let place = text(Property::Location);
    let organizer = event.property(&Property::Organizer).map(person).unwrap_or_default();
    let guests: Vec<_> = event.properties(&Property::Attendee).filter(|it| is_somebody(it)).map(guest).collect();
    Some(Meeting {
        method,
        uid: event.uid()?.to_owned(),
        sequence: event.property(&Property::Sequence).and_then(|it| it.values.first()?.as_integer()).unwrap_or(0),
        one: event.property(&Property::RecurrenceId).and_then(|it| time(it, &zones)).map(|(at, _)| at),
        title: mime::one_line(text(Property::Summary)),
        start,
        end,
        all_day,
        // With the one that is on as the letter comes, wherever it is read.
        repeats: repeats(&calendar, event, date - (end - start) - DAY),
        link: link(event, place, &notes),
        place: if is_link(place) { String::new() } else { mime::one_line(place) },
        notes,
        form: head
            .property(&Property::Prodid)
            .and_then(|it| it.values.first()?.as_text())
            .is_some_and(|by| by.starts_with(FORMS)),
        organizer,
        answer: guests.first().filter(|_| method == Method::Reply).and_then(|guest| guest.answer),
        guests,
    })
}

/// When something is, and whether that is a day without a time.
fn time(entry: &ICalendarEntry, zones: &TzResolver<&str>) -> Option<(i64, bool)> {
    let at = entry.values.first()?.as_partial_date_time()?;
    let zone = zones.resolve_or_default(entry.tz_id());
    Some((at.to_date_time_with_tz(zone)?.timestamp_millis(), at.hour.is_none()))
}

/// How `event` repeats, and when that is from `date` on.
fn repeats(calendar: &ICalendar, event: &ICalendarComponent, date: i64) -> Option<Repeats> {
    let ICalendarValue::RecurrenceRule(rule) = event.property(&Property::Rrule)?.values.first()? else { return None };
    let every = match rule.freq {
        ICalendarFrequency::Daily => Every::Day,
        ICalendarFrequency::Weekly => Every::Week,
        ICalendarFrequency::Monthly => Every::Month,
        ICalendarFrequency::Yearly => Every::Year,
        _ => return None,
    };
    let dates = all_dates(calendar);
    let last = *dates.last()?;
    let ends = (rule.until.is_some() || rule.count.is_some()) && dates.len() < REACH;
    Some(Repeats {
        every,
        interval: rule.interval.unwrap_or(1),
        until: ends.then_some(last),
        dates: next(&dates, date, KEPT),
        rule: wordless(calendar),
    })
}

/// When all of a series begin, as far as that is worked out.
fn all_dates(calendar: &ICalendar) -> Vec<i64> {
    let all = calendar.expand_dates(Tz::UTC, REACH).events;
    let mut dates: Vec<_> = all.iter().map(|it| it.start.timestamp_millis()).collect();
    dates.sort_unstable();
    dates
}

/// The first `most` of them from `date` on, or the last one.
fn next(dates: &[i64], date: i64, most: usize) -> Vec<i64> {
    let next = dates.partition_point(|at| *at < date).min(dates.len().saturating_sub(1));
    dates.iter().skip(next).take(most).copied().collect()
}

/// The file with no more in it than when things are.
fn wordless(calendar: &ICalendar) -> String {
    use Property::{Dtend, Dtstart, Duration, Exdate, Rdate, RecurrenceId, Rrule, Sequence};
    let mut calendar = calendar.clone();
    for event in calendar.components.iter_mut().filter(|it| it.component_type.is_event()) {
        event.component_ids.clear();
        event.entries.retain(|it| {
            matches!(it.name, Dtstart | Dtend | Duration | Rrule | Rdate | Exdate | RecurrenceId | Sequence)
        });
    }
    calendar.to_string()
}

/// Whether it is a person who is asked, and not a room or a projector.
fn is_somebody(entry: &ICalendarEntry) -> bool {
    let kind = entry.parameter(&Parameter::Cutype);
    !matches!(kind, Some(ICalendarParameterValue::Cutype(ICalendarUserTypes::Room | ICalendarUserTypes::Resource)))
}

fn person(entry: &ICalendarEntry) -> Person {
    let address = entry.calendar_address().unwrap_or_default().trim().to_lowercase();
    let name = entry.parameter(&Parameter::Cn).and_then(ICalendarParameterValue::as_text).unwrap_or_default();
    Person::new(mime::name_of(name, &address), address)
}

fn guest(entry: &ICalendarEntry) -> Guest {
    let answer = match entry.parameter(&Parameter::Partstat) {
        Some(ICalendarParameterValue::Partstat(Status::Accepted)) => Some(Answer::Accepted),
        Some(ICalendarParameterValue::Partstat(Status::Tentative)) => Some(Answer::Tentative),
        Some(ICalendarParameterValue::Partstat(Status::Declined)) => Some(Answer::Declined),
        _ => None,
    };
    let role = entry.parameter(&Parameter::Role);
    let optional = ICalendarParticipationRole::OptParticipant;
    Guest { person: person(entry), answer, optional: role == Some(&ICalendarParameterValue::Role(optional)) }
}

/// What the organizer wrote. Google adds how to join, between two such lines.
fn notes(text: &str) -> String {
    const RULE: &str = "-::~:~::~:~";
    let mut added = false;
    let own = text.lines().filter(|line| {
        let rule = line.starts_with(RULE);
        added ^= rule;
        !added && !rule
    });
    let own = own.collect::<Vec<_>>().join("\n");
    // Calendars on the web let people write in bold, and send that as HTML.
    let is_page = ["</", "<br"].iter().any(|tag| own.contains(tag));
    if is_page { Document::from_html(&own.replace('\n', "<br>")).text() } else { own.trim().to_owned() }
}

fn is_link(text: &str) -> bool {
    text.starts_with("https://") && !text.contains(char::is_whitespace)
}

/// Where to join from afar: what the calendar says itself, or a link to a room
/// for that in the place or in the notes.
fn link(event: &ICalendarComponent, place: &str, notes: &str) -> Option<String> {
    let said = ["X-GOOGLE-CONFERENCE", "X-MICROSOFT-SKYPETEAMSMEETINGURL"].map(|name| Property::Other(name.into()));
    let mut said = said.iter().chain([&Property::Conference]).filter_map(|name| event.property(name));
    if let Some(link) = said.find_map(|it| it.values.first()?.as_text().filter(|it| is_link(it))) {
        return Some(link.to_owned());
    }
    let links = |text| LinkFinder::new().kinds(&[LinkKind::Url]).links(text).map(|link| link.as_str().to_owned());
    let is_room = |link: &String| {
        let host = Url::parse(link).ok().and_then(|url| Some(url.host_str()?.to_owned())).unwrap_or_default();
        link.starts_with("https://") && ROOMS.iter().any(|room| host.strip_suffix(room).is_some_and(ends_a_name))
    };
    links(place).chain(links(notes)).find(is_room).or_else(|| is_link(place).then(|| place.to_owned()))
}

/// Whether what stands before a domain leaves it whole: `us02web.` of
/// `us02web.zoom.us`, but not `my` of `myzoom.us`.
fn ends_a_name(before: &str) -> bool {
    before.is_empty() || before.ends_with('.')
}

/// The calendar file that says this of a meeting, as one of its letters at
/// `now` has it.
pub(crate) fn write(meeting: &Meeting, now: i64) -> String {
    let at = |at: i64| ICalendarValue::PartialDateTime(Box::new(PartialDateTime::from_utc_timestamp(at / 1000)));
    let day = |at: i64| ICalendarValue::PartialDateTime(Box::new(PartialDateTime::from_date_timestamp(at / 1000)));
    let name_of = |person: &Person| (!person.name.is_empty()).then(|| ICalendarParameter::cn(person.name.clone()));
    let address_of = |person: &Person| ICalendarValue::Text(format!("mailto:{}", person.address));

    let mut event = ICalendarComponent::new(ICalendarComponentType::VEvent);
    event.add_uid(&meeting.uid);
    event.add_sequence(meeting.sequence);
    event.add_property(Property::Dtstamp, at(now));
    let times = [
        (Property::RecurrenceId, meeting.one),
        (Property::Dtstart, Some(meeting.start)),
        (Property::Dtend, Some(meeting.end)),
    ];
    for (name, time) in times {
        match time {
            Some(time) if meeting.all_day => {
                event.add_property_with_params(name, [ICalendarParameter::value(ICalendarValueType::Date)], day(time));
            }
            Some(time) => event.add_property(name, at(time)),
            None => {}
        }
    }
    if let Some(Repeats { every, interval, .. }) = meeting.repeats {
        let freq = match every {
            Every::Day => ICalendarFrequency::Daily,
            Every::Week => ICalendarFrequency::Weekly,
            Every::Month => ICalendarFrequency::Monthly,
            Every::Year => ICalendarFrequency::Yearly,
        };
        let rule = ICalendarRecurrenceRule { freq, interval: Some(interval), ..Default::default() };
        event.add_property(Property::Rrule, ICalendarValue::RecurrenceRule(Box::new(rule)));
    }
    let texts = [
        (Property::Summary, &meeting.title),
        (Property::Location, meeting.link.as_ref().filter(|_| meeting.place.is_empty()).unwrap_or(&meeting.place)),
        (Property::Description, &meeting.notes),
    ];
    for (name, text) in texts.into_iter().filter(|(_, text)| !text.is_empty()) {
        event.add_property(name, ICalendarValue::Text(text.clone()));
    }
    event.add_property_with_params(Property::Organizer, name_of(&meeting.organizer), address_of(&meeting.organizer));
    for guest in &meeting.guests {
        let status = match guest.answer {
            Some(Answer::Accepted) => Status::Accepted,
            Some(Answer::Tentative) => Status::Tentative,
            Some(Answer::Declined) => Status::Declined,
            None => Status::NeedsAction,
        };
        let optional = guest.optional.then(|| ICalendarParameter::role(ICalendarParticipationRole::OptParticipant));
        let about = [ICalendarParameter::partstat(status)].into_iter().chain(optional).chain(name_of(&guest.person));
        event.add_property_with_params(Property::Attendee, about, address_of(&guest.person));
    }

    let method = match meeting.method {
        Method::Request => ICalendarMethod::Request,
        Method::Cancel => ICalendarMethod::Cancel,
        Method::Reply => ICalendarMethod::Reply,
    };
    let mut calendar = ICalendarComponent::new(ICalendarComponentType::VCalendar);
    calendar.add_property(Property::Prodid, ICalendarValue::Text("-//Lihua//EN".into()));
    calendar.add_property(Property::Version, ICalendarValue::Text("2.0".into()));
    calendar.add_property(Property::Method, ICalendarValue::Method(method));
    calendar.component_ids = vec![1];
    ICalendar { components: vec![calendar, event] }.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_day_ends_at_midnight_where_the_user_is() {
        let file = "BEGIN:VCALENDAR\nMETHOD:REQUEST\nBEGIN:VEVENT\nUID:1\nDTSTART;VALUE=DATE:20270302\n\
            RRULE:FREQ=DAILY\nEND:VEVENT\nEND:VCALENDAR\n";
        let meeting = read(file, 0).unwrap();
        let next = |now: &str, zone: &str| {
            let now = now.parse::<Timestamp>().unwrap().as_millisecond();
            let dates = meeting.clone().at(now, &TimeZone::get(zone).unwrap()).repeats.unwrap().dates;
            Timestamp::from_millisecond(dates[0]).unwrap().to_string()
        };
        // The evening of the 5th, and the night to the 6th.
        assert_eq!(next("2027-03-06T02:00:00Z", "America/Los_Angeles"), "2027-03-05T00:00:00Z");
        assert_eq!(next("2027-03-05T18:00:00Z", "Asia/Shanghai"), "2027-03-06T00:00:00Z");
    }
}
