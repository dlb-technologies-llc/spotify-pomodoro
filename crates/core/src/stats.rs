//! Statistics worked out from the recorded sessions.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use chrono::{DateTime, Datelike, Days, NaiveDate, TimeZone, Timelike};

use crate::session::{Pomodoro, Records, Session};

/// Totals for the pomodoros completed in one period.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PeriodStats {
    pub pomodoros: u32,
    pub focus_seconds: i64,
    pub break_seconds: i64,
    pub focus_overtime_seconds: i64,
    pub break_overtime_seconds: i64,
}

/// One calendar day's activity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DailyActivity {
    pub date: NaiveDate,
    pub count: u32,
    pub focus_seconds: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub total_pomodoros: u32,
    pub completed_pomodoros: u32,
    pub completed_focus_sessions: u32,
    pub completed_break_sessions: u32,
    pub total_focus_seconds: i64,
    pub total_break_seconds: i64,
    pub total_focus_overtime_seconds: i64,
    pub total_break_overtime_seconds: i64,
    /// Consecutive days with a completed pomodoro, ending today or yesterday.
    pub current_streak: u32,
    pub longest_streak: u32,
    /// There is a streak but nothing has been completed today yet.
    pub streak_at_risk: bool,
    pub average_focus_overtime_seconds: i64,
    pub average_break_overtime_seconds: i64,
    /// Focus seconds by weekday (Sunday first) and hour of day.
    pub focus_heatmap: [[i64; 24]; 7],
    pub today: PeriodStats,
    pub week: PeriodStats,
    pub month: PeriodStats,
    pub year: PeriodStats,
    pub all: PeriodStats,
    /// Days with any activity, oldest first.
    pub daily_activity: Vec<DailyActivity>,
}

/// Length of the longest run of consecutive day numbers.
pub fn longest_run(days: &BTreeSet<i32>) -> u32 {
    let mut longest = 0;
    let mut run = 0;
    let mut previous = None;
    for &day in days {
        run = if previous.is_some_and(|p| day - p == 1) {
            run + 1
        } else {
            1
        };
        longest = longest.max(run);
        previous = Some(day);
    }
    longest
}

/// Length of the run of consecutive day numbers ending at `today`.
pub fn current_run(days: &BTreeSet<i32>, today: i32) -> u32 {
    let mut streak = 0;
    while days.contains(&(today - streak as i32)) {
        streak += 1;
    }
    streak
}

fn period(pomodoros: &[&Pomodoro], focus: &[&Session], breaks: &[&Session]) -> PeriodStats {
    let ids: HashSet<&str> = pomodoros.iter().map(|p| p.id.as_str()).collect();
    let own = |sessions: &[&Session], f: fn(&Session) -> i64| -> i64 {
        sessions
            .iter()
            .filter(|s| ids.contains(s.pomodoro_id.as_str()))
            .map(|s| f(s))
            .sum()
    };
    PeriodStats {
        pomodoros: pomodoros.len() as u32,
        focus_seconds: own(focus, |s| s.elapsed_seconds),
        break_seconds: own(breaks, |s| s.elapsed_seconds),
        focus_overtime_seconds: own(focus, Session::overtime),
        break_overtime_seconds: own(breaks, Session::overtime),
    }
}

fn average_overtime(sessions: &[&Session]) -> i64 {
    if sessions.is_empty() {
        return 0;
    }
    let total: i64 = sessions.iter().map(|s| s.overtime()).sum();
    (total as f64 / sessions.len() as f64).round() as i64
}

/// Works out all statistics as of `now`, using its time zone for day boundaries.
/// Weeks start on Sunday.
pub fn compute_stats<Tz: TimeZone>(records: &Records, now: &DateTime<Tz>) -> Stats {
    let zone = now.timezone();
    let local = |millis: i64| zone.timestamp_millis_opt(millis).single();
    let local_date = |millis: i64| local(millis).map(|t| t.date_naive());
    let start_of = |date: NaiveDate| -> i64 {
        date.and_hms_opt(0, 0, 0)
            .and_then(|midnight| zone.from_local_datetime(&midnight).earliest())
            .map_or(i64::MIN, |t| t.timestamp_millis())
    };

    let focus: Vec<&Session> = records
        .focus_sessions
        .iter()
        .filter(|s| s.completed)
        .collect();
    let breaks: Vec<&Session> = records
        .break_sessions
        .iter()
        .filter(|s| s.completed)
        .collect();
    let completed: Vec<(&Pomodoro, i64)> = records
        .pomodoros
        .iter()
        .filter_map(|p| p.completed_at.map(|at| (p, at)))
        .collect();

    let today = now.date_naive();
    let since = |start: NaiveDate| {
        let from = start_of(start);
        let pomodoros: Vec<&Pomodoro> = completed
            .iter()
            .filter(|(_, at)| *at >= from)
            .map(|(p, _)| *p)
            .collect();
        period(&pomodoros, &focus, &breaks)
    };
    let week_start = today - Days::new(u64::from(today.weekday().num_days_from_sunday()));
    let month_start = today.with_day(1).unwrap_or(today);
    let year_start = NaiveDate::from_ymd_opt(today.year(), 1, 1).unwrap_or(today);

    let mut activity: BTreeMap<NaiveDate, (u32, i64)> = BTreeMap::new();
    let mut days_with_pomodoro = BTreeSet::new();
    for (_, at) in &completed {
        if let Some(date) = local_date(*at) {
            activity.entry(date).or_default().0 += 1;
            days_with_pomodoro.insert(date.num_days_from_ce());
        }
    }
    for session in &focus {
        if let Some(date) = session.completed_at.and_then(local_date) {
            activity.entry(date).or_default().1 += session.elapsed_seconds;
        }
    }

    let today_index = today.num_days_from_ce();
    let done_today = days_with_pomodoro.contains(&today_index);
    let streak = current_run(
        &days_with_pomodoro,
        if done_today {
            today_index
        } else {
            today_index - 1
        },
    );

    let mut heatmap = [[0i64; 24]; 7];
    for session in &focus {
        if let Some(started) = local(session.started_at) {
            let day = started.weekday().num_days_from_sunday() as usize;
            heatmap[day][started.hour() as usize] += session.elapsed_seconds;
        }
    }

    let all: Vec<&Pomodoro> = completed.iter().map(|(p, _)| *p).collect();
    Stats {
        total_pomodoros: records.pomodoros.len() as u32,
        completed_pomodoros: completed.len() as u32,
        completed_focus_sessions: focus.len() as u32,
        completed_break_sessions: breaks.len() as u32,
        total_focus_seconds: focus.iter().map(|s| s.elapsed_seconds).sum(),
        total_break_seconds: breaks.iter().map(|s| s.elapsed_seconds).sum(),
        total_focus_overtime_seconds: focus.iter().map(|s| s.overtime()).sum(),
        total_break_overtime_seconds: breaks.iter().map(|s| s.overtime()).sum(),
        current_streak: streak,
        longest_streak: longest_run(&days_with_pomodoro),
        streak_at_risk: !done_today && streak > 0,
        average_focus_overtime_seconds: average_overtime(&focus),
        average_break_overtime_seconds: average_overtime(&breaks),
        focus_heatmap: heatmap,
        today: since(today),
        week: since(week_start),
        month: since(month_start),
        year: since(year_start),
        all: period(&all, &focus, &breaks),
        daily_activity: activity
            .into_iter()
            .map(|(date, (count, focus_seconds))| DailyActivity {
                date,
                count,
                focus_seconds,
            })
            .collect(),
    }
}

/// A gentle look back at one calendar year.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct YearStats {
    /// Pomodoros finished in the year.
    pub sessions: u32,
    pub focus_seconds: i64,
    pub break_seconds: i64,
    /// Focus time spent past the bell, still in the flow.
    pub extra_focus_seconds: i64,
    /// Break time taken past the bell.
    pub extra_break_seconds: i64,
    /// Days with any focus time.
    pub active_days: u32,
    /// The most days in a row with focus time.
    pub longest_run: u32,
    /// The longest single stretch of focus.
    pub longest_focus_seconds: i64,
    /// Focus seconds by the hour of day they started in.
    pub by_hour: [i64; 24],
    /// Focus seconds by weekday, Sunday first.
    pub by_weekday: [i64; 7],
}

impl YearStats {
    fn busiest(values: &[i64]) -> Option<usize> {
        let (index, &most) = values.iter().enumerate().max_by_key(|(_, v)| **v)?;
        (most > 0).then_some(index)
    }

    /// The hour of day with the most focus time, if there is any.
    pub fn favourite_hour(&self) -> Option<usize> {
        Self::busiest(&self.by_hour)
    }

    /// The weekday with the most focus time, Sunday being 0.
    pub fn favourite_weekday(&self) -> Option<usize> {
        Self::busiest(&self.by_weekday)
    }
}

/// Sums up the sessions finished in `year`, using `zone` for day boundaries.
pub fn year_stats<Tz: TimeZone>(records: &Records, year: i32, zone: &Tz) -> YearStats {
    let local = |millis: i64| zone.timestamp_millis_opt(millis).single();
    let in_year = |session: &&Session| {
        session.completed
            && session
                .completed_at
                .and_then(local)
                .is_some_and(|at| at.year() == year)
    };
    let mut stats = YearStats::default();
    let mut days = BTreeSet::new();
    for session in records.focus_sessions.iter().filter(in_year) {
        stats.focus_seconds += session.elapsed_seconds;
        stats.extra_focus_seconds += session.overtime();
        stats.longest_focus_seconds = stats.longest_focus_seconds.max(session.elapsed_seconds);
        if let Some(done) = session.completed_at.and_then(local) {
            days.insert(done.date_naive().num_days_from_ce());
        }
        if let Some(started) = local(session.started_at) {
            stats.by_hour[started.hour() as usize] += session.elapsed_seconds;
            stats.by_weekday[started.weekday().num_days_from_sunday() as usize] +=
                session.elapsed_seconds;
        }
    }
    for session in records.break_sessions.iter().filter(in_year) {
        stats.break_seconds += session.elapsed_seconds;
        stats.extra_break_seconds += session.overtime();
    }
    stats.sessions = records
        .pomodoros
        .iter()
        .filter_map(|p| p.completed_at.and_then(local))
        .filter(|at| at.year() == year)
        .count() as u32;
    stats.active_days = days.len() as u32;
    stats.longest_run = longest_run(&days);
    stats
}

/// One row of the history list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryEntry {
    pub id: String,
    pub label: Option<String>,
    pub created_at: i64,
    pub completed_at: Option<i64>,
    pub focus_seconds: i64,
    pub break_seconds: i64,
    pub overtime_seconds: i64,
}

/// Every pomodoro with its totals, newest first.
pub fn history(records: &Records) -> Vec<HistoryEntry> {
    let mut entries: Vec<HistoryEntry> = records
        .pomodoros
        .iter()
        .map(|pomodoro| {
            let own = |sessions: &[Session]| -> (i64, i64) {
                sessions
                    .iter()
                    .filter(|s| s.completed && s.pomodoro_id == pomodoro.id)
                    .fold((0, 0), |(elapsed, over), s| {
                        (elapsed + s.elapsed_seconds, over + s.overtime())
                    })
            };
            let (focus_seconds, focus_over) = own(&records.focus_sessions);
            let (break_seconds, break_over) = own(&records.break_sessions);
            HistoryEntry {
                id: pomodoro.id.clone(),
                label: pomodoro.label.clone(),
                created_at: pomodoro.created_at,
                completed_at: pomodoro.completed_at,
                focus_seconds,
                break_seconds,
                overtime_seconds: focus_over + break_over,
            }
        })
        .collect();
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.created_at));
    entries
}

/// `1h 5m` or `12m`.
pub fn format_duration(total_seconds: i64) -> String {
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{FixedOffset, Utc};

    const HOUR: i64 = 3_600_000;
    const DAY: i64 = 24 * HOUR;

    /// Wednesday 2026-06-10 12:00 UTC.
    fn noon() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 6, 10, 12, 0, 0).unwrap()
    }

    /// A completed pomodoro: 25+2 minutes of focus, 5 minutes of break.
    fn add(records: &mut Records, id: &str, completed_at: i64) {
        let started = completed_at - HOUR;
        records.pomodoros.push(Pomodoro {
            id: id.into(),
            created_at: started,
            completed_at: Some(completed_at),
            label: None,
        });
        let session = |suffix: &str, configured: i64, elapsed: i64| Session {
            id: format!("{id}-{suffix}"),
            pomodoro_id: id.into(),
            configured_seconds: configured,
            elapsed_seconds: elapsed,
            started_at: started,
            completed_at: Some(completed_at),
            completed: true,
            created_at: started,
        };
        records.focus_sessions.push(session("f", 1500, 1620));
        records.break_sessions.push(session("b", 300, 300));
    }

    #[test]
    fn a_year_is_summed_up_on_its_own() {
        let now = noon();
        let at = now.timestamp_millis();
        let mut records = Records::default();
        add(&mut records, "today", at);
        add(&mut records, "yesterday", at - DAY);
        add(&mut records, "last-year", at - 200 * DAY);

        let year = year_stats(&records, 2026, &Utc);
        assert_eq!(year.sessions, 2);
        assert_eq!(year.focus_seconds, 2 * 1620);
        assert_eq!(year.extra_focus_seconds, 2 * 120);
        assert_eq!(year.break_seconds, 600);
        assert_eq!((year.active_days, year.longest_run), (2, 2));
        assert_eq!(year.longest_focus_seconds, 1620);
        // Both started at 11:00, on a Wednesday and a Tuesday.
        assert_eq!(year.favourite_hour(), Some(11));
        assert_eq!(year.by_weekday[3], 1620);

        assert_eq!(year_stats(&records, 2025, &Utc).sessions, 1);
        let empty = year_stats(&records, 2020, &Utc);
        assert_eq!(empty, YearStats::default());
        assert_eq!(empty.favourite_hour(), None);
    }

    #[test]
    fn empty_history_gives_zeroes() {
        let stats = compute_stats(&Records::default(), &noon());
        assert_eq!(stats, Stats::default());
    }

    #[test]
    fn totals_overtime_and_periods() {
        let now = noon();
        let at = now.timestamp_millis();
        let mut records = Records::default();
        add(&mut records, "today", at - HOUR);
        add(&mut records, "monday", at - 2 * DAY);
        add(&mut records, "last-month", at - 20 * DAY);
        add(&mut records, "last-year", at - 200 * DAY);
        records.pomodoros.push(Pomodoro {
            id: "open".into(),
            created_at: at,
            completed_at: None,
            label: None,
        });

        let stats = compute_stats(&records, &now);
        assert_eq!(stats.total_pomodoros, 5);
        assert_eq!(stats.completed_pomodoros, 4);
        assert_eq!(stats.total_focus_seconds, 4 * 1620);
        assert_eq!(stats.total_focus_overtime_seconds, 4 * 120);
        assert_eq!(stats.average_focus_overtime_seconds, 120);
        assert_eq!(stats.average_break_overtime_seconds, 0);
        assert_eq!(stats.today.pomodoros, 1);
        assert_eq!(stats.week.pomodoros, 2);
        assert_eq!(stats.month.pomodoros, 2);
        assert_eq!(stats.year.pomodoros, 3);
        assert_eq!(stats.all.pomodoros, 4);
        assert_eq!(stats.week.focus_seconds, 2 * 1620);
        assert_eq!(stats.daily_activity.len(), 4);
        assert_eq!(stats.daily_activity.last().unwrap().count, 1);
    }

    #[test]
    fn streak_counts_back_from_today_or_yesterday() {
        let now = noon();
        let at = now.timestamp_millis();
        let mut records = Records::default();
        for days_ago in [1, 2, 3, 6, 7] {
            add(&mut records, &format!("d{days_ago}"), at - days_ago * DAY);
        }
        let stats = compute_stats(&records, &now);
        assert_eq!(stats.current_streak, 3);
        assert_eq!(stats.longest_streak, 3);
        assert!(stats.streak_at_risk);

        add(&mut records, "d0", at - HOUR);
        let stats = compute_stats(&records, &now);
        assert_eq!(stats.current_streak, 4);
        assert!(!stats.streak_at_risk);
    }

    #[test]
    fn day_boundaries_follow_the_time_zone() {
        // 23:30 UTC on the 9th is already the 10th at UTC+2.
        let completed = Utc
            .with_ymd_and_hms(2026, 6, 9, 23, 30, 0)
            .unwrap()
            .timestamp_millis();
        let mut records = Records::default();
        add(&mut records, "late", completed);

        assert_eq!(compute_stats(&records, &noon()).today.pomodoros, 0);
        let plus_two = noon().with_timezone(&FixedOffset::east_opt(2 * 3600).unwrap());
        let stats = compute_stats(&records, &plus_two);
        assert_eq!(stats.today.pomodoros, 1);
        // Started 22:30 UTC Tuesday, which is 00:30 Wednesday at UTC+2.
        assert_eq!(stats.focus_heatmap[3][0], 1620);
    }

    #[test]
    fn runs() {
        let days: BTreeSet<i32> = [1, 2, 3, 7, 8].into_iter().collect();
        assert_eq!(longest_run(&days), 3);
        assert_eq!(current_run(&days, 8), 2);
        assert_eq!(current_run(&days, 5), 0);
        assert_eq!(longest_run(&BTreeSet::new()), 0);
    }

    #[test]
    fn history_is_newest_first_with_totals() {
        let mut records = Records::default();
        add(&mut records, "old", 10 * DAY);
        add(&mut records, "new", 20 * DAY);
        let entries = history(&records);
        assert_eq!(entries[0].id, "new");
        assert_eq!(entries[0].focus_seconds, 1620);
        assert_eq!(entries[0].overtime_seconds, 120);
    }

    #[test]
    fn formats_durations() {
        assert_eq!(format_duration(59), "0m");
        assert_eq!(format_duration(125 * 60), "2h 5m");
    }
}
