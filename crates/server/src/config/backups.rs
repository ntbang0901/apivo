//! `backup:` in `server.yaml`: when backups are made by themselves and how many are kept.

use std::{fmt, path::PathBuf};

use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, Visitor, value::MapAccessDeserializer},
};

/// `backup: off`, or any of `at`, `dir`, `days` and `weeks`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backups {
    pub enabled: bool,
    /// Hour and minute of the machine's clock.
    pub at: (u8, u8),
    /// Defaults to `backups` in the data folder.
    pub dir: Option<PathBuf>,
    /// How many daily and weekly backups are kept.
    pub days: usize,
    pub weeks: usize,
}

impl Default for Backups {
    fn default() -> Self {
        Self {
            enabled: true,
            at: (3, 0),
            dir: None,
            days: 7,
            weeks: 4,
        }
    }
}

impl Backups {
    pub fn off() -> Self {
        Self {
            enabled: false,
            ..Self::default()
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Written {
    at: Option<String>,
    dir: Option<PathBuf>,
    days: Option<usize>,
    weeks: Option<usize>,
}

const WRONG: &str = "backup is off, or has at, dir, days and weeks";

struct Either;

impl<'de> Visitor<'de> for Either {
    type Value = Backups;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(WRONG)
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Backups, E> {
        match text {
            "off" => Ok(Backups::off()),
            _ => Err(E::custom(WRONG)),
        }
    }

    // YAML reads a bare `off` as false.
    fn visit_bool<E: de::Error>(self, on: bool) -> Result<Backups, E> {
        match on {
            false => Ok(Backups::off()),
            true => Err(E::custom(WRONG)),
        }
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Backups, A::Error> {
        let written = Written::deserialize(MapAccessDeserializer::new(map))?;
        let usual = Backups::default();
        let at = match written.at {
            Some(text) => {
                time(&text).ok_or_else(|| de::Error::custom("write backup.at like \"03:00\""))?
            }
            None => usual.at,
        };
        let days = written.days.unwrap_or(usual.days);
        if days == 0 {
            return Err(de::Error::custom("backup.days must be at least 1"));
        }
        Ok(Backups {
            enabled: true,
            at,
            dir: written.dir,
            days,
            weeks: written.weeks.unwrap_or(usual.weeks),
        })
    }
}

fn time(text: &str) -> Option<(u8, u8)> {
    let (hour, minute) = text.split_once(':')?;
    let (hour, minute) = (hour.parse().ok()?, minute.parse().ok()?);
    (hour < 24 && minute < 60).then_some((hour, minute))
}

impl<'de> Deserialize<'de> for Backups {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        from.deserialize_any(Either)
    }
}

#[cfg(test)]
mod tests {
    use crate::config::Config;

    use super::*;

    #[test]
    fn backups_are_on_unless_turned_off_and_typos_are_named() {
        let read = |text: &str| Config::parse(text).map(|config| config.backup);
        assert_eq!(read("tls: self\n").unwrap(), Backups::default());
        assert!(!read("backup: off\n").unwrap().enabled);
        let set = read("backup: { at: \"23:30\", dir: /backups, days: 3, weeks: 0 }\n").unwrap();
        assert_eq!((set.at, set.days, set.weeks), ((23, 30), 3, 0));
        assert_eq!(set.dir, Some("/backups".into()));
        assert!(read("backup: { at: \"25:00\" }\n").is_err());
        assert!(read("backup: { days: 0 }\n").is_err());
        assert!(read("backup: maybe\n").is_err());
        let typo = read("backup: { dri: /x }\n").unwrap_err().to_string();
        assert!(typo.contains("dri"), "{typo}");
    }
}
