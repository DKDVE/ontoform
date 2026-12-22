//! Pinning SQLite's clock (spec 00, build decision B2).
//!
//! Every SQLite "now" (`CURRENT_DATE`, `CURRENT_TIME`, `CURRENT_TIMESTAMP`, `'now'` and the
//! date/time functions called without a time value) reads the time from the connection's VFS.
//! Query connections open the database through a VFS that wraps the platform default and
//! answers only the two clock methods with the pinned instant, so the SQL runs as written.
//! SQLite's profiling timer (`SQLITE_TRACE_PROFILE`) reads the same clock, so it reads zero
//! durations on these connections; the harness times queries with `std::time::Instant`.

use std::ffi::{c_int, CString};
use std::fmt;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::ffi;

use super::error::BenchError;

/// 1970-01-01 00:00 UTC as a Julian day number in milliseconds, SQLite's unit of time.
const UNIX_EPOCH_JULIAN_MS: i64 = 210_866_760_000_000;
/// Milliseconds in a day.
const DAY_MS: i64 = 86_400_000;

/// A date SQLite's "now" is pinned to, at midnight UTC (build decision B2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PinnedClock {
    /// Days since 1970-01-01.
    days: i64,
}

impl PinnedClock {
    /// Parses a date written `YYYY-MM-DD`, as `run.toml` records it.
    ///
    /// # Errors
    ///
    /// [`BenchError::Config`] if `date` is not a valid date in that form.
    pub fn from_date(date: &str) -> Result<Self, BenchError> {
        let invalid = || BenchError::Config(format!("clock `{date}` is not a YYYY-MM-DD date"));
        let bytes = date.as_bytes();
        let shape_ok = bytes.len() == 10
            && bytes[4] == b'-'
            && bytes[7] == b'-'
            && bytes
                .iter()
                .enumerate()
                .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit());
        if !shape_ok {
            return Err(invalid());
        }
        let number =
            |range: std::ops::Range<usize>| date[range].parse::<i64>().map_err(|_| invalid());
        let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
        if year == 0 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return Err(invalid());
        }
        let days = days_from_civil(year, month, day);
        // Round-tripping rejects days past the end of the month, such as 02-30.
        if civil_from_days(days) != (year, month, day) {
            return Err(invalid());
        }
        Ok(Self { days })
    }

    /// Today's date in UTC, for a recording that starts a cache.
    pub fn today() -> Self {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let days = i64::try_from(seconds / 86_400).unwrap_or(0);
        Self { days }
    }

    /// The pinned instant as SQLite reads it: a Julian day number in milliseconds.
    pub fn julian_day_ms(self) -> i64 {
        UNIX_EPOCH_JULIAN_MS + self.days * DAY_MS
    }

    /// Name of the VFS that pins this clock, registered on first use.
    ///
    /// # Errors
    ///
    /// [`BenchError::Sqlite`] if SQLite has no default VFS or refuses the registration.
    pub(crate) fn vfs_name(self) -> Result<String, BenchError> {
        let name = format!("ontoform-clock-{}", self);
        let mut registered = REGISTERED
            .lock()
            .map_err(|_| BenchError::Sqlite("the pinned-clock VFS registry is poisoned".into()))?;
        if !registered.contains(&self.days) {
            register(&name, self.julian_day_ms())?;
            registered.push(self.days);
        }
        Ok(name)
    }
}

impl fmt::Display for PinnedClock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (year, month, day) = civil_from_days(self.days);
        write!(f, "{year:04}-{month:02}-{day:02}")
    }
}

/// Days of the clocks whose VFS is registered; each stays registered for the process.
static REGISTERED: Mutex<Vec<i64>> = Mutex::new(Vec::new());

/// A VFS whose clock methods return `now_ms`. `base` must stay the first field: SQLite hands
/// the callbacks a pointer to it, and they cast that pointer back to the whole struct.
#[repr(C)]
struct PinnedVfs {
    base: ffi::sqlite3_vfs,
    now_ms: i64,
}

/// Registers a copy of the default VFS, named `name`, whose clock is `now_ms`.
fn register(name: &str, now_ms: i64) -> Result<(), BenchError> {
    let sqlite = |message: String| BenchError::Sqlite(message);
    // SAFETY: a null name asks for the default VFS. SQLite initialises itself first and keeps
    // the VFS for the life of the process; the pointer is only read below.
    let default = unsafe { ffi::sqlite3_vfs_find(std::ptr::null()) };
    if default.is_null() {
        return Err(sqlite("SQLite has no default VFS".into()));
    }
    // SAFETY: `default` is non-null and points at an initialised `sqlite3_vfs`, a plain C
    // struct of integers and pointers, so a bitwise copy is a valid value. The copy keeps the
    // default's `pAppData` and methods, which read their state through the VFS pointer they
    // are given, so they work unchanged on the copy. The read includes `pNext`, which
    // `sqlite3_vfs_register` writes; it does not race because every registration in this
    // process goes through this function while the `REGISTERED` lock is held. A call to
    // `sqlite3_vfs_register` anywhere else would break that.
    let mut base = unsafe { std::ptr::read(default) };
    let c_name = CString::new(name).map_err(|e| sqlite(e.to_string()))?;
    base.pNext = std::ptr::null_mut();
    // Leaked: SQLite keeps the name for as long as the VFS is registered, which is forever.
    base.zName = c_name.into_raw();
    base.xCurrentTime = Some(current_time);
    base.xCurrentTimeInt64 = Some(current_time_int64);
    let vfs = Box::into_raw(Box::new(PinnedVfs { base, now_ms }));
    // SAFETY: `vfs` comes from a leaked `Box`, so it is valid and never freed or moved, as
    // `sqlite3_vfs_register` requires; its first field is a complete `sqlite3_vfs`
    // (`#[repr(C)]`), so the cast pointer is one. 0 keeps the default VFS the default.
    let rc = unsafe { ffi::sqlite3_vfs_register(vfs.cast::<ffi::sqlite3_vfs>(), 0) };
    if rc != ffi::SQLITE_OK {
        // The name and the struct stay leaked: at most once per date, and SQLite may hold them.
        return Err(sqlite(format!(
            "SQLite refused the pinned-clock VFS (code {rc})"
        )));
    }
    Ok(())
}

/// `xCurrentTimeInt64`: the pinned instant, in Julian-day milliseconds.
unsafe extern "C" fn current_time_int64(
    vfs: *mut ffi::sqlite3_vfs,
    out: *mut ffi::sqlite3_int64,
) -> c_int {
    // SAFETY: SQLite calls this only through the VFS registered in `register`, whose pointer is
    // the first field of a live `PinnedVfs` (`#[repr(C)]`), so the cast reads that struct; `out`
    // is a valid, writable pointer by the VFS contract.
    unsafe { *out = (*vfs.cast::<PinnedVfs>()).now_ms };
    ffi::SQLITE_OK
}

/// `xCurrentTime`: the pinned instant, as a fractional Julian day.
unsafe extern "C" fn current_time(vfs: *mut ffi::sqlite3_vfs, out: *mut f64) -> c_int {
    // SAFETY: as in `current_time_int64`.
    unsafe { *out = (*vfs.cast::<PinnedVfs>()).now_ms as f64 / DAY_MS as f64 };
    ffi::SQLITE_OK
}

/// Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month_index = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_index + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The date `days` after 1970-01-01, as (year, month, day).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_round_trip() {
        for date in [
            "1970-01-01",
            "2000-02-29",
            "2010-06-15",
            "2026-12-22",
            "9999-12-31",
        ] {
            assert_eq!(PinnedClock::from_date(date).unwrap().to_string(), date);
        }
        assert_eq!(PinnedClock::from_date("1970-01-01").unwrap().days, 0);
        assert_eq!(
            PinnedClock::from_date("2026-12-22")
                .unwrap()
                .julian_day_ms(),
            1_797_897_600_000 + UNIX_EPOCH_JULIAN_MS
        );
    }

    #[test]
    fn bad_dates_are_refused() {
        for date in [
            "",
            "2026-2-1",
            "2026-02-30",
            "2025-02-29",
            "0000-01-01",
            "2026-00-10",
            "abcd-ef-gh",
        ] {
            assert!(PinnedClock::from_date(date).is_err(), "{date}");
        }
    }
}
