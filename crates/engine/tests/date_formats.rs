//! Dates, times and custom currencies in the output of every procedure: a statistic that lies on
//! the variable's scale (mean, median, mode, minimum, maximum, percentile) shows in the
//! variable's format; a spread of dates is a length of time (DTIME); what no date or time
//! shows (a sum or variance of dates, a variance of times) is a plain number. Custom
//! currencies follow SET CCA to CCE. The texts of the dates and times agree with PSPP for
//! the values and minima and maxima, which it shows in the variable's format too.

use statscraft_engine::{Engine, Table, cell_text};
use statscraft_syntax::parse;

/// 2020-01-01, 2021-03-15 and 2022-06-30; 01:00:00, 02:30:30 and 10:20:59; 1, 2 and 4.
const DATA: &str = "DATA LIST LIST /d (ADATE10) t c.
BEGIN DATA
01/01/2020 3600 1
03/15/2021 9030 2
06/30/2022 37259 4
END DATA.
FORMATS t (TIME8) c (CCA8.2).
SET CCA='(,$,,)'.
";

fn run(source: &str) -> Vec<Table> {
    let mut engine = Engine::default();
    let (commands, errors) = parse(&format!("{DATA}{source}"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut tables = Vec::new();
    for c in &commands {
        tables.extend(engine.execute(&c.command).unwrap());
    }
    tables
}

/// The text of every cell of a row.
fn row(t: &Table, r: usize) -> Vec<String> {
    (0..t.columns.len()).map(|c| cell_text(t, r, c)).collect()
}

/// The text of every cell of a column.
fn column(t: &Table, c: usize) -> Vec<String> {
    (0..t.rows.len()).map(|r| cell_text(t, r, c)).collect()
}

/// A cell without a format, rounded to a whole number against the rounding error of a sum of
/// squares of numbers near 1e10.
fn variance(t: &Table, r: usize, c: usize) -> f64 {
    assert!(t.formats.is_empty() || t.formats[r][c].is_empty());
    match t.rows[r][c] {
        statscraft_engine::Cell::Number(n) => n.round(),
        _ => panic!("no number"),
    }
}

#[test]
fn list_shows_dates_times_and_currencies() {
    let t = &run("LIST.")[0];
    assert_eq!(row(t, 0), ["01/01/2020", "01:00:00", "$1.00"]);
    assert_eq!(row(t, 2), ["06/30/2022", "10:20:59", "$4.00"]);
}

#[test]
fn frequencies_show_values_and_statistics_in_the_format() {
    let tables = run(
        "FREQUENCIES d t c /STATISTICS=MEAN MEDIAN MODE STDDEV VARIANCE RANGE \
         MINIMUM MAXIMUM SUM SEMEAN SKEWNESS /PERCENTILES=50.",
    );
    let s = &tables[0];
    // N valid, N missing, then the statistics in the order of the manual's keyword list
    let labels = column(s, 0);
    let at = |name: &str| labels.iter().position(|l| l == name).unwrap();
    let d = |name: &str| cell_text(s, at(name), 2);
    let t = |name: &str| cell_text(s, at(name), 3);
    let c = |name: &str| cell_text(s, at(name), 4);
    assert_eq!(cell_text(s, 0, 2), "3");
    assert_eq!(d("Mean"), "03/26/2021");
    assert_eq!(d("Median"), "03/15/2021");
    assert_eq!(d("Mode"), "01/01/2020");
    assert_eq!(d("Minimum"), "01/01/2020");
    assert_eq!(d("Maximum"), "06/30/2022");
    assert_eq!(d("Std. Deviation"), "455 14:23:25");
    assert_eq!(d("Range"), "911 00:00:00");
    assert_eq!(d("Std. Error of Mean"), "263 00:58:23");
    // seconds since 1582 summed or squared mean nothing as a date
    assert_eq!(d("Sum"), "41508288000");
    assert_eq!(t("Mean"), "04:37:09");
    assert_eq!(t("Std. Deviation"), "05:01:10");
    assert_eq!(t("Range"), "09:20:59");
    assert_eq!(t("Sum"), "13:51:29");
    assert_eq!(t("Variance"), "326548270.33");
    assert_eq!(c("Mean"), "$2.33");
    assert_eq!(c("Variance"), "$2.33");
    assert!(!c("Skewness").contains('$'));
    assert_eq!(cell_text(s, s.rows.len() - 1, 2), "03/15/2021");
    // the frequency table of d: its values as dates
    assert_eq!(
        column(&tables[1], 1)[..3],
        ["01/01/2020", "03/15/2021", "06/30/2022"]
    );
    assert_eq!(column(&tables[3], 1)[..2], ["$1.00", "$2.00"]);
}

#[test]
fn descriptives_means_and_examine_follow_the_same_rules() {
    let t = &run("DESCRIPTIVES d t c /STATISTICS=MEAN STDDEV VARIANCE MIN MAX.")[0];
    assert_eq!(
        t.columns[3..],
        ["Mean", "Std Dev", "Variance", "Minimum", "Maximum"]
    );
    let d = row(t, 0);
    assert_eq!(d[2..5], ["3", "03/26/2021", "455 14:23:25"]);
    assert_eq!(d[6..], ["01/01/2020", "06/30/2022"]);
    // the variance of dates, 1549509212160000 square seconds, is a plain number
    assert_eq!(variance(t, 0, 5), 1_549_509_212_160_000.0);
    assert_eq!(row(t, 1)[3..5], ["04:37:09", "05:01:10"]);
    assert_eq!(row(t, 2)[3..5], ["$2.33", "$1.53"]);

    let tables = run("MEANS t c BY d /CELLS=MEAN COUNT STDDEV MIN.");
    let t = &tables[1];
    assert_eq!(t.title, "Report: t by d");
    // the groups of a date control are labelled with their dates
    assert_eq!(row(t, 0), ["01/01/2020", "01:00:00", "1", "", "01:00:00"]);
    assert_eq!(
        row(t, 3),
        ["Total", "04:37:09", "3", "05:01:10", "01:00:00"]
    );
    assert_eq!(
        row(&tables[2], 3),
        ["Total", "$2.33", "3", "$1.53", "$1.00"]
    );

    let tables = run("EXAMINE t /PERCENTILES(50) /STATISTICS=DESCRIPTIVES EXTREME(1).");
    let descriptives = tables.iter().find(|t| t.title == "Descriptives").unwrap();
    let statistic = |name: &str| {
        let r = (0..descriptives.rows.len())
            .find(|&r| cell_text(descriptives, r, 1) == name)
            .unwrap();
        row(descriptives, r)[3..].to_vec()
    };
    assert_eq!(statistic("Mean"), ["04:37:09", "02:53:53"]);
    assert_eq!(statistic("Median"), ["02:30:30", ""]);
    assert_eq!(statistic("Variance"), ["326548270.33", ""]);
    // a lower confidence limit below zero: -07:51:xx does not fit TIME8, so hh:mm
    assert_eq!(statistic("95% Confidence Interval for Mean")[0], "-07:51");
    assert_eq!(statistic("Range"), ["09:20:59", ""]);
    // skewness has no unit
    assert!(!statistic("Skewness")[0].contains(':'));
    let extremes = tables.iter().find(|t| t.title == "Extreme Values").unwrap();
    assert_eq!(
        column(extremes, extremes.columns.len() - 1),
        ["10:20:59", "01:00:00"]
    );
}

#[test]
fn ctables_summaries_take_date_time_and_currency_formats() {
    let t = &run(
        "CTABLES /TABLE d [MEAN, MINIMUM, STDDEV, VARIANCE] + t [MEAN, MEAN TIME5, \
         VARIANCE] + c [S][MEAN, SUM].",
    )[0];
    assert_eq!(
        row(t, 0)[1..4],
        ["03/26/2021", "01/01/2020", "455 14:23:25"]
    );
    assert_eq!(variance(t, 0, 4), 1_549_509_212_160_000.0);
    // stacked variables share the columns of equal summaries
    assert_eq!(row(t, 1)[1], "04:37:09");
    assert_eq!(row(t, 1)[4..6], ["326548270.33", "04:37"]);
    assert_eq!([row(t, 2)[1].as_str(), &row(t, 2)[6]], ["$2.33", "$7.00"]);
}

/// Every header and cell of the tables, as shown.
fn texts(tables: &[Table]) -> Vec<String> {
    let mut out = Vec::new();
    for t in tables {
        out.extend(t.columns.iter().cloned());
        out.extend((0..t.rows.len()).flat_map(|r| row(t, r)));
    }
    out
}

#[test]
fn groups_and_categories_show_in_their_date_or_currency_format() {
    let groups = "DATA LIST LIST /y (F2.0) g (ADATE10) k (F2.0).
BEGIN DATA
1 01/01/2020 1
2 01/01/2020 1
3 03/15/2021 2
5 03/15/2021 2
END DATA.
FORMATS k (CCA8.2).
SET CCA='(,$,,)'.
";
    let has = |source: &str, wanted: &[&str]| {
        let mut engine = Engine::default();
        let (commands, errors) = parse(&format!("{groups}{source}"));
        assert!(errors.is_empty(), "{errors:?}");
        let mut tables = Vec::new();
        for c in &commands {
            tables.extend(engine.execute(&c.command).unwrap());
        }
        let texts = texts(&tables);
        for text in wanted {
            assert!(
                texts.iter().any(|t| t == text),
                "{source}: no {text} in {texts:?}"
            );
        }
        // 2020-01-01 as seconds and the currency group as a bare number never show
        assert!(
            !texts.iter().any(|t| t.contains("13797")),
            "{source}: {texts:?}"
        );
    };
    has(
        "ONEWAY y BY g /STATISTICS DESCRIPTIVES.",
        &["01/01/2020", "03/15/2021"],
    );
    has(
        "ONEWAY y BY k /STATISTICS DESCRIPTIVES.",
        &["$1.00", "$2.00"],
    );
    has("T-TEST GROUPS=k(1 2) /VARIABLES=y.", &["$1.00", "$2.00"]);
    has("T-TEST GROUPS=k(2) /VARIABLES=y.", &[">= $2.00", "< $2.00"]);
    has(
        "T-TEST GROUPS=g(13797216000) /VARIABLES=y.",
        &[">= 01/01/2020"],
    );
    has("CROSSTABS g BY k.", &["01/01/2020", "$1.00", "$2.00"]);
    has("MEANS y BY k.", &["$1.00", "$2.00"]);
    has("EXAMINE y BY k.", &["$1.00", "$2.00"]);
    has("CTABLES /TABLE k [COUNT].", &["$1.00", "$2.00"]);
    has("SPLIT FILE BY k.\nDESCRIPTIVES y.", &["$1.00", "$2.00"]);
}

#[test]
fn a_custom_currency_needs_three_commas_or_three_periods() {
    let mut engine = Engine::default();
    let (commands, _) = parse("SET CCB='-,$'.");
    let error = engine.execute(&commands[0].command).unwrap_err();
    assert!(error.0.contains("three commas or three periods"), "{error}");
    // the value keeps its case: Dfl is not DFL
    let t =
        &run("SET CCB='-/-.Dfl ..-'.\nFORMATS c (CCB16.2).\nCOMPUTE c = c * -1000.\nLIST c.")[0];
    assert_eq!(
        column(t, 0),
        ["-/-Dfl 1.000,00-", "-/-Dfl 2.000,00-", "-/-Dfl 4.000,00-"]
    );
}

/// STRING writes a number in CCA to CCE as the display of a variable with that format does.
#[test]
fn string_writes_the_custom_currencies() {
    let t = &run(
        "SET CCB='-/-.Dfl ..-'.\nSET CCA='(,$,,)'.\nCOMPUTE c = c * -1000.\n\
         COMPUTE d = c.\nFORMATS d (CCA12.2).\nSTRING sa sb sc (A16).\n\
         COMPUTE sa = STRING(c, CCB16.2).\nCOMPUTE sb = STRING(c, CCA12.2).\n\
         COMPUTE sc = STRING(c, CCC12.2).\nLIST d sa sb sc.",
    )[0];
    let shown = column(t, 0);
    assert_eq!(shown, ["($1,000.00)", "($2,000.00)", "($4,000.00)"]);
    assert_eq!(
        column(t, 1),
        ["-/-Dfl 1.000,00-", "-/-Dfl 2.000,00-", "-/-Dfl 4.000,00-"]
    );
    // the text is right-aligned in the width of the format
    let padded: Vec<String> = shown.iter().map(|s| format!("{s:>12}")).collect();
    assert_eq!(column(t, 2), padded);
    // CCC has its default specification: the minus sign and no symbol
    assert_eq!(
        column(t, 3),
        ["   -1,000.00", "   -2,000.00", "   -4,000.00"]
    );
}

/// DATA LIST reads the date and time input formats: DATETIME (date and time of day), YMDHMS
/// (year, month, day first), TIME (hours, minutes, seconds), MTIME (minutes and seconds) and
/// DTIME (days, then the time). Each value is checked against the same moment built from parts.
#[test]
fn data_list_reads_dates_with_times_and_durations() {
    let tables = run(
        "DATA LIST FIXED /stamp 1-20 (DATETIME) dur 22-29 (TIME) d 31-40 (DTIME) \
         ymd 42-60 (YMDHMS) mt 62-66 (MTIME).\n\
         BEGIN DATA\n\
         01-JAN-2024 10:30:00 01:30:00 2 03:04:05 2024-02-29 23:59:59 12:30\n\
         END DATA.\n\
         COMPUTE ok1 = stamp = DATE.DMY(1, 1, 2024) + TIME.HMS(10, 30, 0).\n\
         COMPUTE ok2 = dur = TIME.HMS(1, 30, 0).\n\
         COMPUTE ok3 = d = TIME.DAYS(2) + TIME.HMS(3, 4, 5).\n\
         COMPUTE ok4 = ymd = DATE.DMY(29, 2, 2024) + TIME.HMS(23, 59, 59).\n\
         COMPUTE ok5 = mt = 12 * 60 + 30.\n\
         FORMATS ok1 TO ok5 (F1).\n\
         LIST ok1 TO ok5.",
    );
    let list = tables.last().unwrap();
    assert_eq!(row(list, 0), ["1", "1", "1", "1", "1"]);
    // a minus sign makes the whole duration negative
    let tables = run(
        "DATA LIST FIXED /dur 1-8 (TIME) d 10-20 (DTIME) mt 22-26 (MTIME).\n\
         BEGIN DATA\n\
         -1:30:00 -1 12:00:00 -5:30\n\
         END DATA.\n\
         COMPUTE ok1 = dur = -TIME.HMS(1, 30, 0).\n\
         COMPUTE ok2 = d = -TIME.HMS(36, 0, 0).\n\
         COMPUTE ok3 = mt = -(5 * 60 + 30).\n\
         FORMATS ok1 TO ok3 (F1).\n\
         LIST ok1 TO ok3.",
    );
    assert_eq!(row(tables.last().unwrap(), 0), ["1", "1", "1"]);
    // a second sign is not a duration
    let tables = run(
        "DATA LIST FIXED /dur 1-9 (TIME) d 11-20 (DTIME) mt 22-27 (MTIME).\n\
         BEGIN DATA\n\
         --1:30:00 1 -10:00 -5:-30\n\
         END DATA.\n\
         COMPUTE n = NMISS(dur, d, mt).\n\
         FORMATS n (F1).\n\
         LIST n.",
    );
    assert_eq!(row(tables.last().unwrap(), 0), ["3"]);
}

#[test]
fn data_list_reads_blank_and_mixed_time_separators() {
    let tables = run(
        "DATA LIST LIST /h (TIME16.2) m (MTIME16.2) d (DTIME16.2) stamp (DATETIME32.2) y (YMDHMS32.2).\n\
         BEGIN DATA\n\
         '9 4 7.25' '82 19.5' '-3 09 : 07 6.5' '29 February, 2028 06 07:08.5' '2043-07-16T08 19 04.125'\n\
         '4::5' '17 60' '2 -7 04' '32 November 2016 09 17:05.25' '2043-07-16T08 19:60'\n\
         END DATA.\n\
         FORMATS ALL (F18.3).\n\
         LIST.",
    );
    let list = tables.last().unwrap();
    assert_eq!(
        row(list, 0),
        [
            "32647.250",
            "4939.500",
            "-292026.500",
            "14054796428.500",
            "14540026744.125"
        ]
    );
    assert_eq!(row(list, 1), [".", ".", ".", ".", "."]);
}

#[test]
fn number_reads_durations_and_names_and_round_trips_their_formats() {
    let tables = run(r"COMPUTE elapsed = NUMBER('+6:04:13:52.25', DTIME18.2).
         COMPUTE clock = NUMBER('4 7 11.5', TIME16.2).
         COMPUTE day = NUMBER('thUr', WKDAY9).
         COMPUTE mon = NUMBER('09', MONTH9).
         COMPUTE names = NUMBER('xi', MONTH9) + NUMBER('jULy', MONTH9).
         COMPUTE short = NUMBER(STRING(day, WKDAY2), WKDAY2) + NUMBER(STRING(mon, MONTH3), MONTH3).
         COMPUTE roundtrip = NUMBER(STRING(elapsed, DTIME16.2), DTIME16.2).
         COMPUTE bad = NMISS(NUMBER('4', WKDAY4), NUMBER('XIII', MONTH9), NUMBER('6.5', MONTH9),
           NUMBER('S', WKDAY2), NUMBER('ju', MONTH9), NUMBER('.', DTIME10), NUMBER('32-FEB-2028', DATE12)).
         FORMATS elapsed clock roundtrip (F14.2) day mon names short bad (F2).
         LIST elapsed clock day mon names short roundtrip bad.");
    assert_eq!(
        row(tables.last().unwrap(), 0),
        [
            "533632.25",
            "14831.50",
            "5",
            "9",
            "18",
            "14",
            "533632.25",
            "7"
        ]
    );
}

#[test]
fn data_list_reads_weekday_names_and_month_codes_in_fixed_fields() {
    let tables = run(
        "DATA LIST FIX /day 1-8 (WKDAY) mon 10-19 (MONTH) elapsed 21-40 (DTIME).\n\
         BEGIN DATA\n\
         We       11         +2 6 11\n\
         7        13         .\n\
         FRIday   Oct        -5:04:17:23\n\
         END DATA.\n\
         FORMATS day mon (F2) elapsed (F14).\n\
         LIST.",
    );
    let list = tables.last().unwrap();
    assert_eq!(row(list, 0), ["4", "11", "195060"]);
    assert_eq!(row(list, 1), [".", ".", "."]);
    assert_eq!(row(list, 2), ["6", "10", "-447443"]);
}
