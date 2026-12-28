//! The language of the study. The Finnish and English text are always written side by side in the same place
//! in the code, so that neither falls behind when the other is changed.
use serde::{Deserialize, Serialize};

/// The language of the report, notes, events and the model's instructions. Old studies are in Finnish.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Fi,
    En,
}
impl Lang {
    /// The default language is not stored, so old saved data and hashes stay unchanged.
    pub fn is_default(&self) -> bool {
        *self == Self::Fi
    }
    pub fn pick<T>(self, fi: T, en: T) -> T {
        match self {
            Self::Fi => fi,
            Self::En => en,
        }
    }
}
/// The application's own message in English. The commands return messages in Finnish, and the user interface
/// reads the counterpart from the same list. An unknown text is returned as such.
pub fn english(fi: &str) -> &str {
    static LIST: std::sync::OnceLock<std::collections::BTreeMap<String, String>> = std::sync::OnceLock::new();
    let list = LIST.get_or_init(|| serde_json::from_str(include_str!("english.json")).unwrap_or_default());
    list.get(fi).map_or(fi, |en| en)
}
/// `format!` in the language of the study: `say!(l, "{n} teemaa", "{n} themes")`. Both use the same values.
#[macro_export]
macro_rules! say {
    ($l:expr, $fi:literal, $en:literal $(, $($a:tt)*)?) => {
        match $l {
            $crate::Lang::Fi => format!($fi $(, $($a)*)?),
            $crate::Lang::En => format!($en $(, $($a)*)?),
        }
    };
}
