//! Tutkimuksen kieli. Suomen- ja englanninkielinen teksti kirjoitetaan aina vierekkäin samaan kohtaan
//! koodia, jotta toinen ei jää jälkeen, kun toista muutetaan.
use serde::{Deserialize, Serialize};

/// Raportin, muistiinpanojen, tapahtumien ja mallin ohjeiden kieli. Vanhat tutkimukset ovat suomeksi.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Fi,
    En,
}
impl Lang {
    /// Oletuskieltä ei tallenneta, joten vanhat tallenteet ja tiivisteet säilyvät ennallaan.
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
/// Sovelluksen oma ilmoitus englanniksi. Komennot palauttavat ilmoitukset suomeksi, ja käyttöliittymä
/// lukee vastineen samasta luettelosta. Tuntematon teksti palautuu sellaisenaan.
pub fn english(fi: &str) -> &str {
    static LIST: std::sync::OnceLock<std::collections::BTreeMap<String, String>> = std::sync::OnceLock::new();
    let list = LIST.get_or_init(|| serde_json::from_str(include_str!("english.json")).unwrap_or_default());
    list.get(fi).map_or(fi, |en| en)
}
/// `format!` tutkimuksen kielellä: `say!(l, "{n} teemaa", "{n} themes")`. Molemmat käyttävät samoja arvoja.
#[macro_export]
macro_rules! say {
    ($l:expr, $fi:literal, $en:literal $(, $($a:tt)*)?) => {
        match $l {
            $crate::Lang::Fi => format!($fi $(, $($a)*)?),
            $crate::Lang::En => format!($en $(, $($a)*)?),
        }
    };
}
