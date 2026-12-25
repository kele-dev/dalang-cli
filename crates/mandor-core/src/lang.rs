//! The language of the texts a person reads: English or Indonesian.
//!
//! Both texts stand side by side where they are used (`tr("Cancel", "Batalkan")`, or
//! `tr!` with format arguments), so none can be missing in one language. A text must be
//! built when it is shown: one kept in a constant would keep the language of the start.
//!
//! The process starts in English and only the desktop app calls [`set_lang`], so the
//! `mandor` command and `mandor mcp` on their own stay English.

use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Deserializer, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Lang {
    #[default]
    En,
    Id,
}

// An unknown value counts as English: a settings file written by another version must
// not count as broken because of it.
impl<'de> Deserialize<'de> for Lang {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        Ok(match value.as_str() {
            Some("id") => Lang::Id,
            _ => Lang::En,
        })
    }
}

static INDONESIAN: AtomicBool = AtomicBool::new(false);

/// Sets the language of every text built from now on.
pub fn set_lang(lang: Lang) {
    INDONESIAN.store(lang == Lang::Id, Ordering::Relaxed);
}

/// The language in use.
pub fn lang() -> Lang {
    if INDONESIAN.load(Ordering::Relaxed) {
        Lang::Id
    } else {
        Lang::En
    }
}

/// The text of the language in use.
pub fn tr(en: &'static str, id: &'static str) -> &'static str {
    match lang() {
        Lang::En => en,
        Lang::Id => id,
    }
}

/// [`tr`] for texts with format arguments; gives a `String`. Both texts take the same
/// arguments.
#[macro_export]
macro_rules! tr {
    ($en:literal, $id:literal $(, $($arg:tt)*)?) => {
        match $crate::lang::lang() {
            $crate::lang::Lang::En => format!($en $(, $($arg)*)?),
            $crate::lang::Lang::Id => format!($id $(, $($arg)*)?),
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    // No test here may call `set_lang`: the tests of one binary share the language.
    #[test]
    fn english_is_the_start_and_takes_arguments() {
        let n = 2;
        assert_eq!(lang(), Lang::En);
        assert_eq!(tr("Cancel", "Batalkan"), "Cancel");
        assert_eq!(tr!("{n} of {}", "{n} dari {}", 3), "2 of 3");
    }

    #[test]
    fn an_unknown_value_counts_as_english() {
        for (json, want) in [
            (r#""id""#, Lang::Id),
            (r#""en""#, Lang::En),
            (r#""fr""#, Lang::En),
            ("null", Lang::En),
            ("3", Lang::En),
        ] {
            assert_eq!(
                serde_json::from_str::<Lang>(json).ok(),
                Some(want),
                "{json}"
            );
        }
        assert_eq!(
            serde_json::to_string(&Lang::Id).ok().as_deref(),
            Some(r#""id""#)
        );
    }
}
