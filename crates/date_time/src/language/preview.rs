//! A sample of how a locale formats dates, times, numbers and amounts.
use super::{installed, installed_id, invalid};
use serde_json::{Value, json};
use std::{collections::BTreeMap, process::Command};

/// `locale -k` output as key/value pairs, with string quotes removed.
pub(super) fn keywords(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|line| line.split_once('='))
        .map(|(k, v)| (k.to_owned(), v.trim_matches('"').to_owned()))
        .collect()
}

/// Inserts `separator` between digit groups; glibc grouping repeats its last size,
/// and -1 stops grouping.
pub(super) fn group(digits: &str, separator: &str, grouping: &str) -> String {
    let sizes: Vec<i64> = grouping
        .split(';')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    if separator.is_empty() || sizes.is_empty() {
        return digits.to_owned();
    }
    let mut parts = vec![];
    let mut rest = digits;
    let mut size = 0;
    for index in 0.. {
        if let Some(&next) = sizes.get(index).filter(|s| **s != 0) {
            size = next;
        }
        if size <= 0 || rest.len() <= size as usize {
            break;
        }
        let (head, tail) = rest.split_at(rest.len() - size as usize);
        parts.push(tail);
        rest = head;
    }
    parts.push(rest);
    parts.reverse();
    parts.join(separator)
}

fn number(value: f64, digits: usize, point: &str, separator: &str, grouping: &str) -> String {
    let text = format!("{value:.digits$}");
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let whole = group(whole, separator, grouping);
    if fraction.is_empty() {
        whole
    } else {
        format!(
            "{whole}{}{fraction}",
            if point.is_empty() { "." } else { point }
        )
    }
}

/// The preview card's text from a locale's `locale -k` and `date` output.
pub(super) fn describe(k: &BTreeMap<String, String>) -> Value {
    let get = |key: &str| k.get(key).map(String::as_str).unwrap_or_default();
    let int = |key: &str| get(key).parse::<i64>().unwrap_or(-1);
    let decimal = number(
        1234567.89,
        2,
        get("decimal_point"),
        get("thousands_sep"),
        get("grouping"),
    );
    let mon_point = Some(get("mon_decimal_point"))
        .filter(|p| !p.is_empty())
        .unwrap_or(get("decimal_point"));
    let digits = usize::try_from(int("frac_digits")).unwrap_or(2);
    let amount = number(
        1234.56,
        digits,
        mon_point,
        get("mon_thousands_sep"),
        get("mon_grouping"),
    );
    let symbol = Some(get("currency_symbol"))
        .filter(|s| !s.is_empty())
        .unwrap_or(get("int_curr_symbol").trim());
    let space = if int("p_sep_by_space") == 1 { " " } else { "" };
    let currency = match (symbol, int("p_cs_precedes")) {
        ("", _) => amount,
        (s, 0) => format!("{amount}{space}{s}"),
        (s, _) => format!("{s}{space}{amount}"),
    };
    let paper = match (int("width"), int("height")) {
        (210, 297) => "A4".to_owned(),
        (216, 279) => "US Letter".to_owned(),
        (w, h) => format!("{w} × {h} mm"),
    };
    json!({
        "number": decimal,
        "currency": currency,
        "measurement": if int("measurement") == 2 { "US customary" } else { "Metric" },
        "paper": paper,
    })
}

/// How a locale formats a fixed sample date, time, number and amount.
pub fn preview(locale: &str) -> Result<Value, String> {
    let installed = installed()?;
    let locale =
        installed_id(locale, &installed).ok_or_else(|| invalid("Choose an installed locale"))?;
    let run = |program: &str, args: &[&str]| -> Result<String, String> {
        let output = Command::new(program)
            .args(args)
            .env_remove("LANGUAGE")
            .env("LC_ALL", locale)
            .env("TZ", "UTC0")
            .output()
            .map_err(|e| format!("{program}: {e}"))?;
        if !output.status.success() || !output.stderr.is_empty() {
            return Err(format!(
                "Cannot preview {locale}: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        String::from_utf8(output.stdout).map_err(|e| e.to_string())
    };
    let keys = run(
        "locale",
        &[
            "-k",
            "LC_NUMERIC",
            "LC_MONETARY",
            "LC_MEASUREMENT",
            "LC_PAPER",
        ],
    )?;
    let dates = run(
        "/usr/bin/date",
        &["--date", "2026-03-14 15:09:00", "+%x%n%X%n%A"],
    )?;
    let mut lines = dates.lines();
    let mut value = describe(&keywords(&keys));
    value["locale"] = json!(locale);
    for key in ["date", "time", "weekday"] {
        value[key] = json!(lines.next().unwrap_or_default());
    }
    Ok(value)
}
