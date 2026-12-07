//! Préparation du texte pour la lecture à voix haute.
//!
//! Deux étapes :
//! 1. [`clean`] transforme un texte brut (copié d'un PDF, d'une note Markdown…) en texte « lisible à l'oral » :
//!    césures recollées, retours à la ligne fusionnés, citations [12] retirées, abréviations développées…
//!    Les nombres, dates et unités sont ensuite verbalisés par le normaliseur intégré au moteur (`fr_fr`).
//! 2. [`split`] découpe ce texte en segments courts (une ou quelques phrases) que le moteur lit un par un.
//!    Chaque segment garde son type de pause (fin de phrase ou fin de paragraphe).

use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

/// Options de nettoyage, exposées dans les réglages de l'application.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CleanOptions {
    /// Retire les appels de citation numériques : [12], [3, 4], [5–8].
    pub remove_numeric_citations: bool,
    /// Retire les citations auteur-année entre parenthèses : (Dupont et al., 2021).
    pub remove_author_year_citations: bool,
    /// Remplace les adresses web et les DOI par « le lien ».
    pub remove_urls: bool,
    /// Développe les abréviations courantes (Fig., et al., cf., p. ex., i.e., …) et les symboles (≤, ±, α…).
    pub expand_abbreviations: bool,
    /// Le texte est du Markdown (notes Obsidian…) : retire la syntaxe (titres, liens, gras, code…).
    pub markdown: bool,
    /// Retire la mise en forme d'un texte collé : syntaxe Markdown, balises HTML, entités (&nbsp; &amp;…).
    pub strip_markup: bool,
}

impl Default for CleanOptions {
    fn default() -> Self {
        Self {
            remove_numeric_citations: true,
            remove_author_year_citations: false,
            remove_urls: true,
            expand_abbreviations: true,
            markdown: false,
            strip_markup: true,
        }
    }
}

/// Un segment de lecture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Segment {
    pub index: usize,
    pub text: String,
    /// Indice du paragraphe (pour l'affichage).
    pub paragraph: usize,
    /// Vrai si le segment termine un paragraphe (pause plus longue après lui).
    pub ends_paragraph: bool,
}

macro_rules! re {
    ($name:ident, $pat:expr) => {
        static $name: Lazy<Regex> = Lazy::new(|| Regex::new($pat).expect($pat));
    };
}

// --- Markdown ---------------------------------------------------------------------------------------------
re!(MD_FRONTMATTER, r"(?s)\A---\n.*?\n---\n");
re!(MD_FENCED_CODE, r"(?ms)^\s*(```|~~~).*?^\s*(```|~~~)\s*$");
re!(MD_HTML_COMMENT, r"(?s)<!--.*?-->");
re!(MD_IMAGE, r"!\[[^\]]*\]\([^)]*\)|!\[\[[^\]]*\]\]");
re!(MD_WIKILINK_ALIAS, r"\[\[[^\]|]*\|([^\]]*)\]\]");
re!(MD_WIKILINK, r"\[\[([^\]#|]*)(#[^\]]*)?\]\]");
re!(MD_LINK, r"\[([^\]]*)\]\([^)]*\)");
re!(MD_HEADING, r"(?m)^\s{0,3}#{1,6}\s+(.*?)\s*#*\s*$");
re!(MD_BLOCKQUOTE, r"(?m)^\s{0,3}>\s?");
re!(MD_LIST, r"(?m)^\s*(?:[-*+]|\d+[.)])\s+(?:\[[ xX]\]\s+)?");
re!(MD_HR, r"(?m)^\s*(?:(?:-\s*){3,}|(?:\*\s*){3,}|(?:_\s*){3,})$");
/// Gras, italique, barré, surligné (la crate `regex` n'a pas de références arrière : un motif par délimiteur).
static MD_EMPH: Lazy<Vec<Regex>> = Lazy::new(|| {
    [
        r"\*\*([^*\n]+?)\*\*",
        r"\b__([^_\n]+?)__\b",
        r"\*([^*\s][^*\n]*?)\*",
        r"\b_([^_\s][^_\n]*?)_\b",
        r"~~([^~\n]+?)~~",
        r"==([^=\n]+?)==",
    ]
    .iter()
    .map(|p| Regex::new(p).expect(p))
    .collect()
});
re!(MD_INLINE_CODE, r"`([^`]*)`");
// Balise isolée citée dans un texte (« la balise <p> ») : on garde son nom pour la lire.
re!(LONE_TAG, r"</?([a-zA-Z][a-zA-Z0-9-]{0,15})\s*/?>");
re!(MD_TABLE_SEP, r"(?m)^\s*\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)*\|?\s*$");
re!(MD_TAG, r"(^|\s)#[\p{L}\d_/-]+");
re!(MD_FOOTNOTE_REF, r"\[\^[^\]]+\]");

fn strip_markdown(s: &str) -> String {
    let s = MD_FRONTMATTER.replace(s, "");
    let s = MD_FENCED_CODE.replace_all(&s, "\n");
    let s = MD_HTML_COMMENT.replace_all(&s, "");
    let s = MD_IMAGE.replace_all(&s, "");
    let s = MD_WIKILINK_ALIAS.replace_all(&s, "$1");
    let s = MD_WIKILINK.replace_all(&s, "$1");
    let s = MD_LINK.replace_all(&s, "$1");
    let s = MD_TABLE_SEP.replace_all(&s, "");
    let s = MD_HR.replace_all(&s, "\n");
    // Un titre devient un paragraphe à part entière, terminé par un point pour marquer la pause.
    let s = MD_HEADING.replace_all(&s, "\n$1.\n");
    let s = MD_BLOCKQUOTE.replace_all(&s, "");
    // Chaque élément de liste devient une « phrase » séparée.
    let s = MD_LIST.replace_all(&s, "\n\n");
    let mut s = s.into_owned();
    for re in MD_EMPH.iter() {
        s = re.replace_all(&s, "$1").into_owned();
    }
    let s = MD_INLINE_CODE.replace_all(&s, "$1");
    let s = MD_FOOTNOTE_REF.replace_all(&s, "");
    let s = MD_TAG.replace_all(&s, "$1");
    // Cellules de tableau : on remplace les barres par des virgules.
    s.lines()
        .map(|l| {
            let t = l.trim();
            if t.starts_with('|') && t.ends_with('|') && t.len() > 1 {
                let cells: Vec<&str> = t[1..t.len() - 1].split('|').map(str::trim).filter(|c| !c.is_empty()).collect();
                format!("{}.", cells.join(", "))
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

// --- HTML -------------------------------------------------------------------------------------------------
re!(HTML_DROP, r"(?is)<(script|style|noscript|svg|head)\b[^>]*>.*?</\s*(script|style|noscript|svg|head)\s*>");
re!(HTML_BLOCK, r"(?i)</?(p|div|br|li|ul|ol|h[1-6]|tr|table|section|article|blockquote|header|footer|nav|pre|hr)\b[^>]*/?>");
re!(HTML_TAG, r"</?[a-zA-Z][a-zA-Z0-9-]*(?:\s[^<>]*)?/?>");
re!(HTML_CLOSING, r"</[a-zA-Z][a-zA-Z0-9-]*\s*>|<br\s*/?>|<!DOCTYPE|<html");
re!(HTML_ENTITY, r"&(#\d{1,6}|#[xX][0-9a-fA-F]{1,6}|[a-zA-Z]{2,8});");

/// Le texte ressemble-t-il à du HTML (et pas à une simple mention de balise comme « la balise <p> ») ?
pub fn looks_like_html(s: &str) -> bool {
    HTML_CLOSING.find_iter(s).count() >= 2 || s.trim_start().starts_with("<!") || s.trim_start().starts_with("<html")
}

/// Décode les entités HTML courantes : &nbsp; &amp; &eacute; &#233; &#xE9;…
pub fn decode_entities(s: &str) -> String {
    HTML_ENTITY
        .replace_all(s, |c: &regex::Captures| {
            let e = &c[1];
            if let Some(num) = e.strip_prefix('#') {
                let v = if let Some(h) = num.strip_prefix(['x', 'X']) { u32::from_str_radix(h, 16).ok() } else { num.parse().ok() };
                return v.and_then(char::from_u32).map(|ch| ch.to_string()).unwrap_or_default();
            }
            match e {
                "nbsp" | "ensp" | "emsp" | "thinsp" => " ",
                "amp" => "&",
                "lt" => "<",
                "gt" => ">",
                "quot" => "\"",
                "apos" => "'",
                "rsquo" | "lsquo" => "’",
                "laquo" => "«",
                "raquo" => "»",
                "ldquo" => "“",
                "rdquo" => "”",
                "hellip" => "…",
                "mdash" => "—",
                "ndash" => "–",
                "eacute" => "é",
                "egrave" => "è",
                "ecirc" => "ê",
                "agrave" => "à",
                "acirc" => "â",
                "ccedil" => "ç",
                "ocirc" => "ô",
                "ucirc" => "û",
                "ugrave" => "ù",
                "icirc" => "î",
                "iuml" => "ï",
                "euml" => "ë",
                "oelig" => "œ",
                "Eacute" => "É",
                "Agrave" => "À",
                "Ccedil" => "Ç",
                "deg" => "°",
                "euro" => "€",
                "times" => "×",
                "plusmn" => "±",
                "le" => "≤",
                "ge" => "≥",
                _ => return c[0].to_string(),
            }
            .to_string()
        })
        .into_owned()
}

/// Convertit du HTML en texte : scripts et styles retirés, blocs → paragraphes, balises retirées, entités décodées.
pub fn strip_html(s: &str) -> String {
    let s = HTML_DROP.replace_all(s, "");
    let s = HTML_BLOCK.replace_all(&s, "\n\n");
    let s = HTML_TAG.replace_all(&s, "");
    decode_entities(&s)
}

// --- Nettoyage général -------------------------------------------------------------------------------------
re!(HYPHEN_BREAK, r"(\p{Ll})-[ \t]*\n[ \t]*(\p{Ll})");
re!(PARA_BREAK, r"\n[ \t]*\n\s*");
re!(SPACES, r"[ \t\u{00A0}\u{202F}\u{2009}]+");
re!(NUM_CITATION, r"\s?\[\s*\d+(?:\s*[-–—,;]\s*\d+)*\s*\]");
re!(AUTHOR_YEAR, r"\s?\((?:[^()]*?\p{Lu}[^()]*?,?\s(?:19|20)\d{2}[a-z]?(?:;\s*)?)+\)");
re!(URL, r"(?i)\b(?:https?://|www\.)[^\s)>\]]+|\bdoi:\s*\S+|\b10\.\d{4,9}/[^\s)]+");
re!(SPACE_BEFORE_PUNCT, r"\s+([,.)\]])");
re!(MULTI_PUNCT, r"([,;:])\s*([,;:.])");
re!(EMPTY_PARENS, r"\(\s*\)|\[\s*\]");

/// Abréviations et symboles développés (motif, remplacement). L'ordre compte.
static ABBREVIATIONS: Lazy<Vec<(Regex, &'static str)>> = Lazy::new(|| {
    let pairs: &[(&str, &str)] = &[
        (r"\bet al\.", "et collaborateurs"),
        (r"\b[Ff]igs?\.\s*", "figure "),
        (r"\b[Tt]abs?\.\s*", "tableau "),
        (r"\b[ÉéEe]qs?\.\s*", "équation "),
        (r"\b[Ss]ect?\.\s*", "section "),
        (r"\b[Cc]hap\.\s*", "chapitre "),
        (r"\b[Rr]éf\.\s*", "référence "),
        (r"\b[Vv]ol\.\s*", "volume "),
        (r"\bpp?\.\s*(\d)", "page $1"),
        (r"\b[Cc]f\.\s*", "voir "),
        (r"\b[Pp]\.\s?ex\.", "par exemple"),
        (r"(?i)\bi\.\s?e\.,?", "c'est-à-dire"),
        (r"(?i)\be\.\s?g\.,?", "par exemple"),
        (r"\bvs\.?\s", "contre "),
        (r"\bresp\.\s*", "respectivement "),
        (r"\bapprox\.\s*", "environ "),
        (r"\b[Nn]°\s*", "numéro "),
        (r"\bM\.\s(\p{Lu})", "Monsieur $1"),
        (r"\bMme\.?\s(\p{Lu})", "Madame $1"),
        (r"\bDr\.?\s(\p{Lu})", "Docteur $1"),
        (r"\bPr\.?\s(\p{Lu})", "Professeur $1"),
        (r"\s?≤\s?", " inférieur ou égal à "),
        (r"\s?≥\s?", " supérieur ou égal à "),
        (r"\s?≠\s?", " différent de "),
        (r"\s?≈\s?", " environ "),
        (r"\s?±\s?", " plus ou moins "),
        (r"\s?×\s?", " fois "),
        (r"\s?→\s?", ", vers "),
        (r"\s?⇒\s?", ", donc "),
        (r"∞", "l'infini"),
        (r"\s<\s", " inférieur à "),
        (r"\s>\s", " supérieur à "),
        (r"α", "alpha"),
        (r"β", "bêta"),
        (r"γ", "gamma"),
        (r"δ", "delta"),
        (r"Δ", "delta"),
        (r"ε", "epsilon"),
        (r"θ", "thêta"),
        (r"λ", "lambda"),
        (r"μ", "mu"),
        (r"π", "pi"),
        (r"σ", "sigma"),
        (r"Σ", "somme"),
        (r"φ", "phi"),
        (r"ω", "oméga"),
        (r"\s?•\s?", ". "),
    ];
    pairs.iter().map(|(p, r)| (Regex::new(p).expect(p), *r)).collect()
});

/// Nettoie un texte brut pour la lecture à voix haute.
pub fn clean(input: &str, opts: &CleanOptions) -> String {
    // Unicode : forme composée, ligatures (ﬁ, ﬂ…) via NFKC uniquement sur les ligatures pour ne pas abîmer le reste.
    let mut s: String = input
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .flat_map(|c| match c {
            '\u{FB00}'..='\u{FB06}' => c.to_string().nfkc().collect::<Vec<_>>(),
            '\u{00AD}' | '\u{200B}' | '\u{FEFF}' => vec![], // tiret conditionnel, espaces invisibles
            '\u{2010}' | '\u{2011}' => vec!['-'],
            _ => vec![c],
        })
        .collect::<String>()
        .nfc()
        .collect();

    if opts.markdown || opts.strip_markup {
        if looks_like_html(&s) {
            s = strip_html(&s);
        } else {
            s = LONE_TAG.replace_all(&decode_entities(&s), "$1").into_owned();
        }
        s = strip_markdown(&s);
    }

    // Césures de fin de ligne : « connais-\nsance » → « connaissance ».
    s = HYPHEN_BREAK.replace_all(&s, "$1$2").into_owned();

    if opts.remove_urls {
        s = URL.replace_all(&s, "le lien").into_owned();
    }
    if opts.remove_numeric_citations {
        s = NUM_CITATION.replace_all(&s, "").into_owned();
    }
    if opts.remove_author_year_citations {
        s = AUTHOR_YEAR.replace_all(&s, "").into_owned();
    }
    if opts.expand_abbreviations {
        for (re, rep) in ABBREVIATIONS.iter() {
            s = re.replace_all(&s, *rep).into_owned();
        }
    }

    // Paragraphes : une ligne vide sépare deux paragraphes, un simple retour à la ligne est une coupure de mise en page.
    let paragraphs: Vec<String> = PARA_BREAK
        .split(&s)
        .map(|p| {
            let joined = p.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
            let joined = SPACES.replace_all(&joined, " ");
            let joined = EMPTY_PARENS.replace_all(&joined, "");
            let joined = SPACE_BEFORE_PUNCT.replace_all(&joined, "$1");
            let joined = MULTI_PUNCT.replace_all(&joined, "$2");
            joined.trim().to_string()
        })
        .filter(|p| p.chars().any(|c| c.is_alphanumeric()))
        .collect();
    paragraphs.join("\n\n")
}

/// Mots après lesquels un point ne termine pas la phrase.
const NON_TERMINAL: &[&str] = &[
    "M", "Mme", "Mlle", "Dr", "Pr", "St", "Ste", "av", "apr", "J.-C", "env", "etc", "ex", "vol", "n", "p", "pp",
    "fig", "Fig", "éd", "coll", "cf", "Inc", "Ltd", "Jr", "Sr", "vs", "No", "al",
];

/// Découpe le texte nettoyé en phrases (positions de fin, en octets).
fn sentence_ends(p: &str) -> Vec<usize> {
    let chars: Vec<(usize, char)> = p.char_indices().collect();
    let mut ends = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let (pos, c) = chars[i];
        if matches!(c, '.' | '!' | '?' | '…') {
            // Avaler la ponctuation et les guillemets/parenthèses fermants qui suivent.
            let mut j = i + 1;
            while j < chars.len() && matches!(chars[j].1, '.' | '!' | '?' | '…' | '»' | '"' | '”' | ')' | '\'' | '’') {
                j += 1;
            }
            let at_end = j >= chars.len();
            let followed_by_space = !at_end && chars[j].1.is_whitespace();
            if at_end || followed_by_space {
                // Regarde le mot avant le point.
                let word_start = p[..pos].rfind(|ch: char| ch.is_whitespace() || ch == '(').map(|k| k + 1).unwrap_or(0);
                let word = &p[word_start..pos];
                let is_abbrev = c == '.'
                    && (NON_TERMINAL.contains(&word)
                        || (word.chars().count() == 1 && word.chars().all(|ch| ch.is_uppercase())));
                // Le mot suivant doit commencer par une majuscule, un chiffre ou un guillemet pour couper.
                let next_ok = at_end || {
                    let mut k = j;
                    while k < chars.len() && chars[k].1.is_whitespace() {
                        k += 1;
                    }
                    k >= chars.len()
                        || chars[k].1.is_uppercase()
                        || chars[k].1.is_numeric()
                        || matches!(chars[k].1, '«' | '"' | '“' | '(' | '-' | '–' | '—')
                };
                if !is_abbrev && next_ok {
                    let end = if at_end { p.len() } else { chars[j].0 };
                    ends.push(end);
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    if ends.last().copied() != Some(p.len()) {
        ends.push(p.len());
    }
    ends
}

/// Coupe une phrase trop longue sur la ponctuation faible (; : , —) la plus proche du milieu.
fn split_long(sentence: &str, max_chars: usize) -> Vec<String> {
    if sentence.chars().count() <= max_chars {
        return vec![sentence.to_string()];
    }
    let target = sentence.len() / 2;
    let candidates: Vec<usize> = sentence
        .char_indices()
        .filter(|(_, c)| matches!(c, ';' | ':' | ',' | '—' | '–'))
        .map(|(i, c)| i + c.len_utf8())
        .filter(|&i| i > 20 && i + 20 < sentence.len())
        .collect();
    let cut = candidates
        .iter()
        .copied()
        .min_by_key(|&i| (i as isize - target as isize).unsigned_abs())
        .or_else(|| {
            // Pas de ponctuation : on coupe sur l'espace le plus proche du milieu.
            sentence
                .char_indices()
                .filter(|(_, c)| c.is_whitespace())
                .map(|(i, _)| i)
                .min_by_key(|&i| (i as isize - target as isize).unsigned_abs())
        });
    match cut {
        Some(i) if i > 0 && i < sentence.len() => {
            let (a, b) = sentence.split_at(i);
            let mut out = split_long(a.trim(), max_chars);
            out.extend(split_long(b.trim(), max_chars));
            out
        }
        _ => vec![sentence.to_string()],
    }
}

/// Découpe un texte nettoyé en segments de lecture.
///
/// Les phrases courtes d'un même paragraphe sont regroupées jusqu'à `max_chars` caractères pour garder une
/// intonation naturelle ; les phrases trop longues sont coupées sur la ponctuation.
pub fn split(cleaned: &str, max_chars: usize) -> Vec<Segment> {
    let max_chars = max_chars.clamp(60, 600);
    let mut out = Vec::new();
    for (pi, para) in cleaned.split("\n\n").map(str::trim).filter(|p| !p.is_empty()).enumerate() {
        let mut sentences = Vec::new();
        let mut start = 0;
        for end in sentence_ends(para) {
            let s = para[start..end].trim();
            if !s.is_empty() {
                sentences.extend(split_long(s, max_chars));
            }
            start = end;
        }
        let mut current = String::new();
        let mut para_segments = Vec::new();
        for s in sentences {
            if !current.is_empty() && current.chars().count() + 1 + s.chars().count() > max_chars {
                para_segments.push(std::mem::take(&mut current));
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(&s);
        }
        if !current.is_empty() {
            para_segments.push(current);
        }
        let n = para_segments.len();
        for (k, text) in para_segments.into_iter().enumerate() {
            out.push(Segment { index: out.len(), text, paragraph: pi, ends_paragraph: k + 1 == n });
        }
    }
    out
}

/// Raccourci : nettoie puis découpe.
pub fn prepare(input: &str, opts: &CleanOptions, max_chars: usize) -> Vec<Segment> {
    split(&clean(input, opts), max_chars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_pdf_lines_and_hyphenation() {
        let raw = "Les réseaux de neu-\nrones profonds sont\nutilisés partout.\n\nNouveau paragraphe.";
        let c = clean(raw, &CleanOptions::default());
        assert_eq!(c, "Les réseaux de neurones profonds sont utilisés partout.\n\nNouveau paragraphe.");
    }

    #[test]
    fn removes_citations_and_urls() {
        let raw = "Ce résultat est connu [12, 13] et confirmé [4–7]. Voir https://exemple.org/papier.pdf pour plus.";
        let c = clean(raw, &CleanOptions::default());
        assert_eq!(c, "Ce résultat est connu et confirmé. Voir le lien pour plus.");
    }

    #[test]
    fn author_year_optional() {
        let raw = "Comme montré (Dupont et al., 2021; Martin, 2019), la méthode fonctionne.";
        let o = CleanOptions { remove_author_year_citations: true, ..Default::default() };
        assert_eq!(clean(raw, &o), "Comme montré, la méthode fonctionne.");
    }

    #[test]
    fn expands_abbreviations() {
        let raw = "Selon Martin et al. (Fig. 3), on a p ≤ 0,05, cf. Tab. 2.";
        let c = clean(raw, &CleanOptions::default());
        assert_eq!(c, "Selon Martin et collaborateurs (figure 3), on a p inférieur ou égal à 0,05, voir tableau 2.");
    }

    #[test]
    fn strips_markdown_obsidian() {
        let raw = "---\ntags: [x]\n---\n# Titre\n\nUn **lien** vers [[Note cible|la note]] et [site](https://a.b).\n\n- point un\n- point deux\n\n```python\nprint(1)\n```\n";
        let o = CleanOptions { markdown: true, ..Default::default() };
        let c = clean(raw, &o);
        assert_eq!(c, "Titre.\n\nUn lien vers la note et site.\n\npoint un\n\npoint deux");
    }

    #[test]
    fn strips_pasted_html() {
        let raw = "<html><head><style>p{color:red}</style></head><body><h1>Titre</h1><p>Un&nbsp;texte <strong>important</strong> &amp; utile.</p><script>alert(1)</script></body></html>";
        assert_eq!(clean(raw, &CleanOptions::default()), "Titre\n\nUn texte important & utile.");
    }

    #[test]
    fn strips_pasted_markdown_without_heading() {
        let raw = "Voici un **point clé** et un [lien](https://exemple.org).\n\n- premier\n- second";
        assert_eq!(clean(raw, &CleanOptions::default()), "Voici un point clé et un lien.\n\npremier\n\nsecond");
    }

    #[test]
    fn mentioned_tags_are_read_by_name() {
        let raw = "Des balises comme <p> ou <strong> resteraient.";
        assert_eq!(clean(raw, &CleanOptions::default()), "Des balises comme p ou strong resteraient.");
    }

    #[test]
    fn keeps_plain_text_untouched() {
        // La syntaxe Markdown n'est retirée que si elle est complète : underscores et étoiles isolés restent.
        let raw = "Le fichier mon_script_final.py calcule 3 * 4 = 12, et a < b reste vrai.";
        assert_eq!(
            clean(raw, &CleanOptions::default()),
            "Le fichier mon_script_final.py calcule 3 * 4 = 12, et a inférieur à b reste vrai."
        );
    }

    #[test]
    fn sentence_split_respects_abbreviations_and_decimals() {
        let segs = split("Le Dr. Martin mesure 3.5 kg. M. Durand confirme ! Est-ce vrai ? Oui.", 60);
        let texts: Vec<_> = segs.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, vec!["Le Dr. Martin mesure 3.5 kg. M. Durand confirme !", "Est-ce vrai ? Oui."]);
    }

    #[test]
    fn groups_short_sentences_and_marks_paragraphs() {
        let segs = split("Une. Deux. Trois.\n\nQuatre.", 300);
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].text, "Une. Deux. Trois.");
        assert!(segs[0].ends_paragraph);
        assert_eq!(segs[1].paragraph, 1);
    }

    #[test]
    fn splits_long_sentences_on_punctuation() {
        let long = "Cette phrase est volontairement très longue, elle contient plusieurs propositions séparées par des virgules, et elle doit être coupée proprement pour que le modèle la lise sans problème.";
        let segs = split(long, 100);
        assert!(segs.len() >= 2, "{segs:?}");
        assert!(segs.iter().all(|s| s.text.chars().count() <= 100));
        let rejoined = segs.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
        assert_eq!(rejoined, long);
    }
}
