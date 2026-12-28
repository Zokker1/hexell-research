//! Short method guides for the laboratory. The planner sees only the list, and the full text of the chosen
//! guide is given to the author and the checker of the experiment. Thus guides can be added without lengthening every request.

use super::Lang;

pub(super) struct Method {
    pub id: &'static str,
    /// When the method is suitable.
    pub fits: &'static str,
    pub guide: &'static str,
}
/// Both lists have the same methods in the same order.
const METHODS: [Method; 8] = [
    Method {
        id: "simulaatio",
        fits: "satunnainen tai monen osan ilmiö, jota ei voi laskea suoraan",
        guide: "Kirjoita malli auki: mitä arvotaan, mistä jakaumasta ja miksi. Käytä yhtä satunnaislähdettä, joka saa siemenen (numpy.random.default_rng(seed)). Toista kymmeniätuhansia kertoja, jos aika riittää, ja palauta keskiarvon lisäksi hajonta tai väli. Tarkista malli ensin tapauksella, jonka tulos tunnetaan. Muuta yhtä oletusta kerrallaan ja katso, kääntyykö päätelmä. Simulaatio kertoo, mitä oletuksista seuraa, ei sitä, pitävätkö oletukset todellisuudessa.",
    },
    Method {
        id: "tilastotesti",
        fits: "ero, yhteys tai vaikutuksen suuruus aineistossa",
        guide: "Päätä testi ennen tuloksen katsomista. Ilmoita vaikutuksen suuruus ja luottamusväli, älä pelkkää p-arvoa. Käytä permutaatiotestiä tai bootstrapia (scipy.stats), jos jakauman muodosta ei ole varmuutta. Jos vertailuja on monta, korjaa siitä. Tarkista, riittääkö otos: aja sama testi keinotekoisella aineistolla, jossa ero tiedetään, ja laske, kuinka usein testi löytää sen. Yhteys ei todista syytä.",
    },
    Method {
        id: "koneoppiminen",
        fits: "ennustamisen, luokittelun tai oppimismenetelmän vertailu",
        guide: "Erota opetus- ja testiaineisto ennen mitään muuta käsittelyä. Skaalaus, piirteiden valinta ja säätö tehdään vain opetusosalla (sklearn Pipeline). Vertaa yksinkertaiseen perusmalliin, esimerkiksi DummyClassifier tai lineaarinen malli, ja anna sille sama säätövaiva. Käytä samoja jakoja molemmille. Valitse mittari tehtävän mukaan: epätasaisessa aineistossa tarkkuus johtaa harhaan. Aineistoksi käyvät sklearn.datasets-kirjaston mukana tulevat (load_digits, load_breast_cancer, load_wine, load_diabetes) ja make_-funktiot, ei fetch_, koska verkkoa ei ole. Kokeile useampaa kuin yhtä aineistoa, ennen kuin yleistät.",
    },
    Method {
        id: "optimointi",
        fits: "parhaan ratkaisun etsintä tai hakumenetelmän vertailu",
        guide: "Kirjoita kohdefunktio ja rajoitteet näkyviin. Vertaa satunnaishakuun, joka saa saman määrän kohdefunktion kutsuja. Aloita useasta lähtöpisteestä, sillä yksi ajo voi jäädä paikalliseen optimiin. Tarkista, että löydetty ratkaisu täyttää rajoitteet, laskemalla ne uudelleen. Jos pieni tapaus voidaan ratkaista käymällä kaikki vaihtoehdot läpi, vertaa siihen.",
    },
    Method {
        id: "algoritmi",
        fits: "uuden algoritmin oikeellisuus, nopeus tai skaalautuminen",
        guide: "Tarkista ensin oikeellisuus: vertaa tulosta hitaaseen mutta varmaan toteutukseen sadoilla satunnaisilla pienillä syötteillä ja reunatapauksilla (tyhjä, yksi alkio, samat arvot). Vertaa vasta sitten nopeutta tunnettuun menetelmään samoilla syötteillä. Laske mieluummin perusoperaatioita kuin sekunteja, sillä ajoaika vaihtelee. Käytä vähintään neljää syötekokoa ja sovita kasvu log–log-asteikolla. Mittaa myös huonoin tapaus, ei vain satunnaista syötettä.",
    },
    Method {
        id: "vastaesimerkki",
        fits: "matemaattinen väite tai sääntö, jonka voi kumota yksi tapaus",
        guide: "Käy läpi kaikki pienet tapaukset järjestyksessä ja sen jälkeen satunnaisia suurempia. Käytä tarkkoja lukuja (int, fractions.Fraction), jotta pyöristys ei tuota väärää osumaa. Tulosta ensimmäinen vastaesimerkki kokonaan ja tarkista se toisella tavalla. Palauta myös, montako tapausta käytiin läpi ja kuinka suuriin asti. Vaikka vastaesimerkkiä ei löydy, väitettä ei ole todistettu.",
    },
    Method {
        id: "dynaaminen",
        fits: "ajassa muuttuva järjestelmä tai differentiaaliyhtälö",
        guide: "Kirjoita tilamuuttujat, yksiköt ja yhtälöt näkyviin. Ratkaise scipy.integrate.solve_ivp-funktiolla ja toista puolitetulla askeleella tai tiukemmalla toleranssilla: tuloksen pitää pysyä samana. Tarkista säilyvä suure tai tunnettu erikoistapaus. Kokeile, miten tulos riippuu alkuarvoista ja epävarmimmasta parametrista.",
    },
    Method {
        id: "numeerinen",
        fits: "kaava, likiarvo tai raja-arvo, jonka voi laskea kahdella tavalla",
        guide: "Laske sama suure kahdella toisistaan riippumattomalla tavalla, esimerkiksi kaavalla ja suoraan summaamalla tai integroimalla. Kasvata tarkkuutta ja katso, lähestyykö tulos samaa arvoa. Varo hyvin suurten ja pienten lukujen vähennystä: käytä tarvittaessa decimal- tai fractions-kirjastoa. Palauta menetelmien ero omana tuloksenaan.",
    },
];
const METHODS_EN: [Method; 8] = [
    Method {
        id: "simulation",
        fits: "a random phenomenon or one with many parts that cannot be calculated directly",
        guide: "Write the model out: what is drawn at random, from which distribution and why. Use one source of randomness that gets the seed (numpy.random.default_rng(seed)). Repeat tens of thousands of times if there is time, and return the spread or an interval as well as the mean. First check the model on a case whose result is known. Change one assumption at a time and see whether the conclusion turns. A simulation tells what follows from the assumptions, not whether the assumptions hold in reality.",
    },
    Method {
        id: "statistical_test",
        fits: "a difference, an association or an effect size in data",
        guide: "Decide on the test before looking at the result. Report the effect size and a confidence interval, not only a p-value. Use a permutation test or a bootstrap (scipy.stats) if you are not sure of the shape of the distribution. If there are many comparisons, correct for them. Check whether the sample is large enough: run the same test on artificial data where the difference is known and count how often the test finds it. An association does not prove a cause.",
    },
    Method {
        id: "machine_learning",
        fits: "a comparison of prediction, classification or learning methods",
        guide: "Separate the training and test data before any other processing. Scaling, feature selection and tuning are done on the training part only (sklearn Pipeline). Compare with a simple baseline model, for example DummyClassifier or a linear model, and give it the same tuning effort. Use the same splits for both. Choose the metric by the task: accuracy is misleading on unbalanced data. Suitable data are those that come with sklearn.datasets (load_digits, load_breast_cancer, load_wine, load_diabetes) and the make_ functions, not fetch_, because there is no network. Try more than one data set before you generalise.",
    },
    Method {
        id: "optimisation",
        fits: "a search for the best solution or a comparison of search methods",
        guide: "Write out the objective function and the constraints. Compare with a random search that gets the same number of objective function calls. Start from several points, because one run can stay in a local optimum. Check that the solution found meets the constraints by calculating them again. If a small case can be solved by going through every option, compare with that.",
    },
    Method {
        id: "algorithm",
        fits: "the correctness, speed or scaling of a new algorithm",
        guide: "Check correctness first: compare the result with a slow but certain implementation on hundreds of small random inputs and on edge cases (empty, one element, equal values). Only then compare the speed with a known method on the same inputs. Count basic operations rather than seconds, because run time varies. Use at least four input sizes and fit the growth on a log–log scale. Also measure the worst case, not only random input.",
    },
    Method {
        id: "counterexample",
        fits: "a mathematical claim or rule that a single case can refute",
        guide: "Go through all small cases in order and then larger random ones. Use exact numbers (int, fractions.Fraction) so that rounding does not produce a false hit. Print the first counterexample in full and check it in another way. Also return how many cases were examined and up to what size. Even if no counterexample is found, the claim has not been proved.",
    },
    Method {
        id: "dynamics",
        fits: "a system that changes over time or a differential equation",
        guide: "Write out the state variables, units and equations. Solve with scipy.integrate.solve_ivp and repeat with half the step or a tighter tolerance: the result must stay the same. Check a conserved quantity or a known special case. Try how the result depends on the initial values and the most uncertain parameter.",
    },
    Method {
        id: "numerical",
        fits: "a formula, approximation or limit that can be calculated in two ways",
        guide: "Calculate the same quantity in two independent ways, for example with the formula and by direct summation or integration. Increase the precision and see whether the result approaches the same value. Beware of subtracting very large and very small numbers: use the decimal or fractions library if needed. Return the difference between the methods as a result of its own.",
    },
];
pub(super) fn methods(l: Lang) -> &'static [Method] {
    l.pick(&METHODS, &METHODS_EN)
}
/// The model may use the identifier of either language. The guide is given in the language of the study.
pub(super) fn guide(id: &str, l: Lang) -> Option<&'static Method> {
    let n = METHODS.iter().zip(&METHODS_EN).position(|(fi, en)| [fi.id, en.id].contains(&id))?;
    methods(l).get(n)
}
