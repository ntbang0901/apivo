//! Value generators that the app's dynamic variables do not parameterise: the random ranges of JetBrains and
//! REST Client, and offset or formatted times. A pre-request script computes them into variables.

/// Text replacing `{{$…}}`, and the statement to run before sending.
pub(super) struct Generated {
    pub text: String,
    pub setup: String,
}

/// `index` keeps variable names unique within a request.
pub(super) fn generate(system: &str, index: usize) -> Option<Generated> {
    let (stem, value) = if let Some(call) = system.strip_prefix("random.") {
        ("random", random(call)?)
    } else if let Some(range) = system.strip_prefix("randomInt ") {
        ("randomInt", rest_client_int(range)?)
    } else {
        ("time", time(system)?)
    };
    let name = format!("{stem}_{index}");
    Some(Generated {
        setup: format!("pm.variables.set('{name}', {value});"),
        text: format!("{{{{{name}}}}}"),
    })
}

/// REST Client's `{{$randomInt 1 10}}` picks from 1 to 9.
fn rest_client_int(range: &str) -> Option<String> {
    let mut bounds = range.split_whitespace().map(str::parse::<i32>);
    let (Some(Ok(low)), Some(Ok(high)), None) = (bounds.next(), bounds.next(), bounds.next())
    else {
        return None;
    };
    let width = i64::from(high) - i64::from(low);
    (width > 0).then(|| format!("Math.floor(Math.random() * {width}) + ({low})"))
}

/// `integer(1, 10)`, `float(0, 1)`, `alphabetic(8)`…
fn random(call: &str) -> Option<String> {
    const LETTERS: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    /// Anything longer is no longer a value of a request.
    const LONGEST: usize = 10_000;
    let (name, arguments) = call.strip_suffix(')')?.split_once('(')?;
    let arguments: Vec<&str> = arguments.split(',').map(str::trim).collect();
    let letters = match name {
        "integer" | "float" => {
            let [low, high] = arguments[..] else {
                return None;
            };
            let low: f64 = low.parse().ok().filter(|one: &f64| one.is_finite())?;
            let high: f64 = high.parse().ok().filter(|one: &f64| one.is_finite())?;
            let width = high - low;
            if width <= 0.0 {
                return None;
            }
            return Some(match name {
                "integer" => format!("Math.floor(Math.random() * {width}) + ({low})"),
                _ => format!("Math.random() * {width} + ({low})"),
            });
        }
        "alphabetic" => LETTERS.to_owned(),
        "alphanumeric" => format!("{LETTERS}0123456789"),
        "hexadecimal" => "0123456789ABCDEF".to_owned(),
        _ => return None,
    };
    let [length] = arguments[..] else {
        return None;
    };
    let length: usize = length.parse().ok().filter(|one| *one <= LONGEST)?;
    let count = letters.len();
    Some(format!(
        "Array.from({{ length: {length} }}, () => '{letters}'[Math.floor(Math.random() * {count})]).join('')"
    ))
}

/// `timestamp -1 d`, `datetime iso8601`, `localDatetime "DD/MM/YYYY" 1 y`.
fn time(system: &str) -> Option<String> {
    let (name, rest) = system.split_once(' ').unwrap_or((system, ""));
    let rest = rest.trim();
    let (pattern, offset) = match name {
        "timestamp" => ("", rest),
        "datetime" | "localDatetime" => match rest.chars().next()? {
            quote @ ('"' | '\'') => {
                let (pattern, offset) = rest[1..].split_once(quote)?;
                // The pattern goes into a string of the script.
                if pattern.is_empty() || pattern.contains(['\'', '\\']) {
                    return None;
                }
                (pattern, offset.trim())
            }
            _ => rest.split_once(' ').unwrap_or((rest, "")),
        },
        _ => return None,
    };
    let quoted = rest.starts_with(['"', '\'']);
    let mut at = match name {
        "datetime" => "require('moment').utc()".to_owned(),
        _ => "require('moment')()".to_owned(),
    };
    if !offset.is_empty() {
        let (amount, unit) = offset.split_once(' ')?;
        let amount: i64 = amount.parse().ok()?;
        let unit = Some(unit.trim())
            .filter(|unit| ["y", "M", "w", "d", "h", "m", "s", "ms"].contains(unit))?;
        at = format!("{at}.add({amount}, '{unit}')");
    }
    let local = name == "localDatetime";
    Some(match pattern {
        _ if name == "timestamp" => format!("{at}.unix()"),
        _ if quoted => format!("{at}.format('{pattern}')"),
        "iso8601" if local => format!("{at}.format()"),
        "iso8601" => format!("{at}.toISOString()"),
        "rfc1123" if local => format!("{at}.locale('en').format('ddd, DD MMM YYYY HH:mm:ss ZZ')"),
        "rfc1123" => format!("{at}.toDate().toUTCString()"),
        _ => return None,
    })
}
