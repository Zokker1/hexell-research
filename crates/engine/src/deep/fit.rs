//! Aineiston sovittaminen mallin syötteeseen. Kun kaikki ei mahdu, jokaisesta kohdasta lyhennetään vähän
//! sen sijaan, että luettelon loppu putoaisi pois. Jos jotain jää silti pois, kutsuja saa siitä määrän.
use super::*;

/// Lyhin pätkä tavuina, josta muistiinpanon asian vielä ymmärtää.
const READABLE: usize = 120;
/// Luettelossa muistiinpanosta näytetään enintään tämän verran.
const LONGEST: usize = 500;

/// Kohdan enimmäispituus, jolla kaikki mahtuvat: lyhyet kokonaan, pitkistä sama määrä.
pub(super) fn cap(lens: impl IntoIterator<Item = usize>, room: usize) -> usize {
    let mut lens: Vec<usize> = lens.into_iter().collect();
    lens.sort_unstable();
    let (mut left, mut n) = (room, lens.len());
    for len in lens {
        if len.saturating_mul(n) > left {
            return left / n;
        }
        left -= len;
        n -= 1;
    }
    usize::MAX
}
/// Tekstin alku enintään `most` tavuna. Katkeaa mieluiten sanan jälkeen.
pub(super) fn cut(s: &str, most: usize) -> String {
    if s.len() <= most {
        return s.into();
    }
    let Some(mut end) = most.checked_sub('…'.len_utf8()) else { return String::new() };
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    let head = &s[..end];
    let head = head.rfind(char::is_whitespace).filter(|i| *i > end / 2).map_or(head, |i| &head[..i]);
    format!("{}…", head.trim_end())
}
/// Pitkä teksti lyhyempänä: jokaisen kappaleen alku jää, joten myös lopun asiat näkyvät.
fn condense(text: &str, room: usize) -> String {
    if text.len() <= room {
        return text.into();
    }
    let parts: Vec<&str> = text.split("\n\n").map(str::trim).filter(|p| !p.is_empty()).collect();
    let most = cap(parts.iter().map(|p| p.len()), room.saturating_sub(parts.len() * 2));
    let out = parts.iter().map(|p| cut(p, most)).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n\n");
    cut(&out, room)
}
/// Raportin luvut yhteenvedon kirjoittajalle. Lyhyen luvun käyttämättä jäänyt tila menee pitkille.
pub(super) fn texts(list: &[&str], room: usize) -> Vec<String> {
    // Rivinvaihdot ja lainausmerkit vievät JSON-muodossa hieman lisää tilaa.
    let most = cap(list.iter().map(|s| s.len()), room * 9 / 10);
    list.iter().map(|s| condense(s, most)).collect()
}
/// Mitkä muistiinpanot mallille näytetään ja kuinka pitkinä.
pub(super) struct Listing {
    pub picks: Vec<usize>,
    pub most: usize,
}
impl Listing {
    pub fn claim(&self, n: &Note) -> String {
        cut(&n.claim, self.most)
    }
}
/// Kaikki muistiinpanot, jos jokaisesta mahtuu ymmärrettävä osa. Muuten otos, jossa jokainen teema on
/// mukana ja vahvimmat lähteet ovat ensin. `extra` = yhden kohdan muut kentät tavuina.
pub(super) fn listing(notes: &[Note], live: &[usize], room: usize, extra: usize) -> Listing {
    let most = cap(live.iter().map(|n| notes[*n].claim.len()), room.saturating_sub(live.len() * extra)).min(LONGEST);
    if most >= READABLE {
        return Listing { picks: live.to_vec(), most };
    }
    let most = READABLE * 3 / 2;
    let mut themes: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for n in live {
        themes.entry(notes[*n].theme.as_str()).or_default().push(*n);
    }
    for list in themes.values_mut() {
        list.sort_by_key(|n| (std::cmp::Reverse(weight(&notes[*n])), *n));
    }
    let count = (room / (extra + most)).clamp(1, live.len().max(1));
    let mut picks: Vec<usize> = (0..live.len()).flat_map(|k| themes.values().filter_map(move |v| v.get(k).copied())).take(count).collect();
    picks.sort_unstable();
    Listing { picks, most }
}
/// Muistiinpanon painoarvo, kun kaikki eivät mahdu.
pub(super) fn weight(n: &Note) -> i32 {
    let origin = match n.origin {
        Some(Origin::Tutkimus | Origin::Viranomainen) => 2,
        Some(Origin::Kaupallinen) => 0,
        _ => 1,
    };
    origin * 2 + i32::from(n.support == Support::Direct)
}
/// Luvun aineisto. Ensin lyhenee kenttä `long` (lainaus), sitten väite. Vasta sen jälkeen kohtia jää pois,
/// painoarvoltaan pienimmät ensin. Palauttaa myös pois jääneiden määrän.
pub(super) fn pack(mut items: Vec<Value>, weights: &[i32], room: usize, long: &str) -> (Vec<Value>, usize) {
    let size = |v: &Value| v.to_string().len() + 1;
    let total = |items: &[Value]| items.iter().map(size).sum::<usize>();
    for (key, least) in [(long, 0), ("claim", READABLE)] {
        let all = total(&items);
        if all <= room {
            return (items, 0);
        }
        let lens: Vec<usize> = items.iter().map(|v| v[key].as_str().map_or(0, str::len)).collect();
        let rest = all - lens.iter().sum::<usize>();
        let most = cap(lens, room.saturating_sub(rest));
        // Muutaman sanan lainaus ei auta kirjoittajaa.
        let most = if most < 40 { 0 } else { most }.max(least);
        for v in &mut items {
            if let Some(s) = v[key].as_str().map(|s| cut(s, most)) {
                v[key] = json!(s);
            }
        }
    }
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by_key(|i| (std::cmp::Reverse(weights.get(*i).copied().unwrap_or(0)), *i));
    let mut used = 0;
    let keep: BTreeSet<usize> = order
        .into_iter()
        .take_while(|i| {
            used += size(&items[*i]);
            used <= room
        })
        .collect();
    let left = items.len() - keep.len();
    (items.into_iter().enumerate().filter(|(i, _)| keep.contains(i)).map(|(_, v)| v).collect(), left)
}
#[cfg(test)]
mod tests {
    use super::*;
    pub(in crate::deep) fn note(theme: &str, claim: &str) -> Note {
        serde_json::from_value(json!({"theme":theme,"claim":claim,"quote":"lainaus","source":{"url":"https://a.example/","version":"v","paragraph":1},"title":null,"published":null,"support":"Direct","reason":"r"})).unwrap()
    }
    #[test]
    fn short_texts_stay_whole_and_long_ones_share_the_rest() {
        assert_eq!(cap([10, 100, 200], 210), 100);
        assert_eq!(cap([10, 20], 30), usize::MAX);
        assert_eq!(cap([], 0), usize::MAX);
        assert_eq!(cap([5, 5], 0), 0);
        assert_eq!(cut("yksi kaksi kolme", 14), "yksi kaksi…");
        assert_eq!(cut("ääää", 6), "ä…");
        assert_eq!(cut("ääää", 2), "");
        // Pitkän luvun viimeinenkin kappale näkyy yhteenvedon kirjoittajalle.
        let long = (1..=20).map(|i| format!("Kappale {i} alkaa. {}", "täytettä ".repeat(80))).collect::<Vec<_>>().join("\n\n");
        let out = texts(&["Lyhyt luku.", &long], 4_000);
        assert_eq!(out[0], "Lyhyt luku.");
        assert!(out[1].contains("Kappale 1 alkaa") && out[1].contains("Kappale 20 alkaa"), "{}", out[1]);
        assert!(json!(out).to_string().len() <= 4_000);
        assert_eq!(texts(&["a", &long], 100_000)[1], long);
    }
    #[test]
    fn listing_always_fits_and_covers_every_theme() {
        let mut notes: Vec<Note> = (0..3_000).map(|i| note(&format!("t{}", i % 7), &format!("Väite {i} {}", "sana ".repeat(40)))).collect();
        notes[2_999].origin = Some(Origin::Tutkimus);
        let all: Vec<usize> = (0..notes.len()).collect();
        for room in [500, 20_000, 200_000, 2_000_000] {
            let l = listing(&notes, &all, room, 100);
            let size: usize = l.picks.iter().map(|n| l.claim(&notes[*n]).len() + 100).sum();
            assert!(size <= room && !l.picks.is_empty(), "{room} {size}");
            assert_eq!(l.picks.len() == notes.len(), room == 2_000_000);
            assert!(l.picks.windows(2).all(|w| w[0] < w[1]));
            if room >= 20_000 {
                assert_eq!(l.picks.iter().map(|n| &notes[*n].theme).collect::<BTreeSet<_>>().len(), 7);
                assert!(l.picks.contains(&2_999), "vahvin lähde on mukana");
            }
        }
    }
    #[test]
    fn quotes_shorten_before_claims_and_nothing_is_dropped_silently() {
        let items: Vec<Value> = (0..10).map(|i| json!({"claim":format!("Väite {i} {}", "a ".repeat(100)),"quote":"b ".repeat(200)})).collect();
        let size = |v: &[Value]| v.iter().map(|v| v.to_string().len() + 1).sum::<usize>();
        let weights: Vec<i32> = (0..10).map(|i| i32::from(i == 9)).collect();
        assert_eq!(pack(items.clone(), &weights, 100_000, "quote").0, items);
        let (some, left) = pack(items.clone(), &weights, 4_000, "quote");
        assert!(left == 0 && size(&some) <= 4_000 && some[0]["claim"] == items[0]["claim"] && some[0]["quote"].as_str().unwrap().ends_with('…'));
        let (some, left) = pack(items.clone(), &weights, 1_700, "quote");
        assert!(left == 0 && size(&some) <= 1_700 && some[0]["quote"] == "" && some[9]["claim"].as_str().unwrap().starts_with("Väite 9"));
        let (some, left) = pack(items, &weights, 700, "quote");
        assert!(left == 10 - some.len() && left > 0 && size(&some) <= 700);
        assert!(some.last().unwrap()["claim"].as_str().unwrap().starts_with("Väite 9"), "painavin säilyy");
    }
}
