//! Data sources that generate values: generated once during import and written to the data file.

use rand::RngExt;
use s1post_dynamic::generate;

use super::Room;
use crate::xml::Element;

/// Stops a mistyped number from creating a huge file in the workspace.
const MOST_ROWS: usize = 10_000;

/// How the values of one property are generated.
enum Kind {
    /// Cycle through this list.
    Cycle(Vec<String>),
    OneOf(Vec<String>),
    Between {
        low: i64,
        step: i64,
        steps: i64,
        in_order: bool,
    },
    /// A dynamic variable of the app.
    Dynamic(&'static str),
}

pub fn read(configuration: &Element, columns: &[String]) -> Result<Vec<Vec<String>>, String> {
    let kinds = columns
        .iter()
        .map(|name| kind(configuration, name))
        .collect::<Result<Vec<_>, _>>()?;
    let count = configuration
        .child_text("generatedDataCount")
        .trim()
        .parse::<usize>();
    let count = count.unwrap_or(10).min(MOST_ROWS);
    let mut room = Room::new();
    (0..count)
        .map(|row| kinds.iter().map(|one| room.keep(&one.value(row))).collect())
        .collect()
}

fn kind(configuration: &Element, name: &str) -> Result<Kind, String> {
    let text = |key: String| configuration.child_text(&key).trim().to_owned();
    let number = (0..1000).find(|at| text(format!("PropertyName{at}")) == name);
    let Some(number) = number else {
        return Err(format!(
            "the generator data source does not say how property \"{name}\" is generated"
        ));
    };
    let written = text(format!("GeneratorType{number}"));
    let unknown = || {
        format!(
            "this data source generates values, and the app cannot generate type {written} of property \"{name}\" yet"
        )
    };
    match written.as_str() {
        "INT" => integer(&text, name).ok_or_else(unknown),
        "SET" => {
            let key = format!("ValueFromSetStrings{name}");
            let values: Vec<String> = configuration
                .children_named(&key)
                .map(Element::text)
                .collect();
            if values.is_empty() {
                return Err(unknown());
            }
            match text(format!("ValueFromSetIsSequenceValue{name}")) == "true" {
                true => Ok(Kind::Cycle(values)),
                false => Ok(Kind::OneOf(values)),
            }
        }
        // Strings with `%…` macros or regular expressions cannot be copied verbatim.
        "CUSTOM" => {
            let format =
                configuration.child_text(&format!("CustomStringDataGeneratorFormat{name}"));
            match format.contains(['%', '[', '{', '\\', '*', '+', '?', '(', '|']) {
                true => Err(unknown()),
                false => Ok(Kind::Cycle(vec![format.to_owned()])),
            }
        }
        "NAME" => match text(format!("NameTypeName{number}")).as_str() {
            "FirstName" => Ok(Kind::Dynamic("$randomFirstName")),
            "LastName" => Ok(Kind::Dynamic("$randomLastName")),
            "FullName" => Ok(Kind::Dynamic("$randomFullName")),
            _ => Err(unknown()),
        },
        "CITY" => Ok(Kind::Dynamic("$randomCity")),
        "BOOL" => Ok(Kind::Dynamic("$randomBoolean")),
        "COMP" if text(format!("ComputerAddressType{name}")) == "IPv4" => {
            Ok(Kind::Dynamic("$randomIP"))
        }
        _ => Err(unknown()),
    }
}

fn integer(text: &impl Fn(String) -> String, name: &str) -> Option<Kind> {
    let setting = |which: &str| text(format!("IntegerDataGenerator{which}{name}"));
    let low: i64 = setting("MinValue").parse().ok()?;
    let high: i64 = setting("MaxValue").parse().ok()?;
    let step = setting("StepValue").parse::<i64>().unwrap_or(1).max(1);
    Some(Kind::Between {
        low,
        step,
        steps: high.checked_sub(low).filter(|width| *width >= 0)? / step,
        in_order: setting("ConsequentValues") == "true",
    })
}

impl Kind {
    fn value(&self, row: usize) -> String {
        match self {
            Kind::Cycle(values) => values[row % values.len()].clone(),
            Kind::OneOf(values) => values[rand::rng().random_range(0..values.len())].clone(),
            &Kind::Between {
                low,
                step,
                steps,
                in_order,
            } => {
                let at = match in_order {
                    true => row as i64 % steps.saturating_add(1),
                    false => rand::rng().random_range(0..=steps),
                };
                (low + at * step).to_string()
            }
            Kind::Dynamic(name) => generate(name).unwrap_or_default(),
        }
    }
}
