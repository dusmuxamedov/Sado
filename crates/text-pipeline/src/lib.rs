#![forbid(unsafe_code)]
//! Pure, deterministic Uzbek text post-processing.
//!
//! No I/O, no network, no globals, no unsafe. Everything here is unit-tested.
//!
//! Main stages, in order:
//! 1. Normalise apostrophe variants (`o‘`, `o'`, `oʻ` -> `oʻ`; same for `g`).
//! 2. Uzbek/Russian/English voice commands (`yangi qator`, `abzas`,
//!    `oʻchirib tashla`, plus Russian and English equivalents).
//! 3. Snippet expansion (spoken trigger -> template).
//! 4. Personal dictionary replacements (word-boundary aware; optional
//!    case sensitivity per entry).
//! 5. Optional filler-word removal.
//! 6. Foreign-word isolation and Uzbek script conversion:
//!    - Russian words are written in Cyrillic and wrapped in `"..."`.
//!    - English words are wrapped in `"..."` in Latin letters.
//!    - Uzbek text is converted to the selected script:
//!      `LatinNew` (2026 alphabet: ö, ğ, ş, ç), `LatinOld` (1995: oʻ, gʻ,
//!      sh, ch), or `Cyrillic`.
//! 7. Whitespace and sentence-capitalisation cleanup.

use serde::{Deserialize, Serialize};

/// Target writing system for Uzbek output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UzbekScript {
    /// 2026 Uzbek Latin alphabet: Oʻ->Ö, Gʻ->Ğ, Sh->Ş, Ch->Ç.
    #[default]
    LatinNew,
    /// 1995–2026 Uzbek Latin alphabet: oʻ, gʻ, sh, ch.
    LatinOld,
    /// Uzbek Cyrillic.
    Cyrillic,
}

impl UzbekScript {
    pub fn as_str(self) -> &'static str {
        match self {
            UzbekScript::LatinNew => "latin_new",
            UzbekScript::LatinOld => "latin_old",
            UzbekScript::Cyrillic => "cyrillic",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "latin_new" | "new" | "yangi" => Some(UzbekScript::LatinNew),
            "latin_old" | "old" | "eski" => Some(UzbekScript::LatinOld),
            "cyrillic" | "kirill" | "uz-cyrl" | "uz_cyrl" => Some(UzbekScript::Cyrillic),
            _ => None,
        }
    }
}

/// One personal dictionary replacement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DictionaryEntry {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub case_sensitive: bool,
}

/// One snippet: a short spoken trigger expands to a template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snippet {
    pub trigger: String,
    pub expansion: String,
}

/// Processing options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipelineOptions {
    pub script: UzbekScript,
    pub remove_fillers: bool,
}

impl Default for PipelineOptions {
    fn default() -> Self {
        Self {
            script: UzbekScript::LatinNew,
            remove_fillers: false,
        }
    }
}

/// Runs the complete pipeline on a raw TinyASR transcript.
pub fn process(
    text: &str,
    opts: &PipelineOptions,
    dictionary: &[DictionaryEntry],
    snippets: &[Snippet],
) -> String {
    let mut s = normalize_input(text);
    s = apply_voice_commands(&s);
    s = apply_snippets(&s, snippets);
    s = apply_dictionary(&s, dictionary);
    if opts.remove_fillers {
        s = remove_fillers(&s);
    }
    s = localize_words(&s, opts.script);
    normalize_spacing(&s)
}

// ---------------------------------------------------------------------------
// Normalisation
// ---------------------------------------------------------------------------

fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '‘' | '’' | 'ʻ' | 'ʼ' | 'ʹ' | '`')
}

fn is_o(c: char) -> bool {
    c == 'o' || c == 'O'
}

fn is_g(c: char) -> bool {
    c == 'g' || c == 'G'
}

/// Normalise all apostrophe variants and `o/g` letter variants.
pub fn normalize_input(text: &str) -> String {
    let mut s = text.replace(['«', '»', '“', '”'], "\"");
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + 8);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if (is_o(c) || is_g(c)) && chars.get(i + 1).copied().is_some_and(is_apostrophe) {
            out.push(if c.is_uppercase() {
                c.to_ascii_uppercase()
            } else {
                c.to_ascii_lowercase()
            });
            out.push('ʻ');
            i += 2;
            continue;
        }
        if is_apostrophe(c) {
            // Remaining apostrophes are the Uzbek tutuq belgisi.
            out.push('\'');
            i += 1;
            continue;
        }
        out.push(c);
        i += 1;
    }
    s = out;
    s.trim().to_string()
}

fn collapse_spaces_line(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_space = false;
    for c in s.chars() {
        if c == ' ' || c == '\t' {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(c);
            last_space = false;
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Word-boundary phrase matching (Unicode-aware, case-insensitive optional)
// ---------------------------------------------------------------------------

fn eq_ci(a: char, b: char) -> bool {
    if a == b {
        return true;
    }
    a.to_lowercase().eq(b.to_lowercase())
}

fn find_phrase_from(
    hay: &str,
    phrase: &str,
    from_byte: usize,
    case_sensitive: bool,
) -> Option<(usize, usize)> {
    if phrase.is_empty() || from_byte > hay.len() {
        return None;
    }
    let phrase_chars: Vec<char> = phrase.chars().collect();
    let mut start = from_byte;
    while start < hay.len() && !hay.is_char_boundary(start) {
        start += 1;
    }
    if start >= hay.len() {
        return None;
    }
    let before_ok = |ch: Option<char>| ch.is_none_or(|c| !c.is_alphanumeric());
    for (rel, first) in hay[start..].char_indices() {
        let abs = start + rel;
        if !before_ok(hay[..abs].chars().next_back()) {
            // Could still be the first char of the phrase if the previous char
            // is part of another word; then this position cannot match.
        }
        let mut it = hay[abs..].chars();
        let mut matched = true;
        let mut end = abs;
        for &pc in &phrase_chars {
            let Some(hc) = it.next() else {
                matched = false;
                break;
            };
            if abs != start || rel == 0 {
                // boundary check only for the first character of a match
            }
            let ok = if case_sensitive {
                hc == pc
            } else {
                eq_ci(hc, pc)
            };
            if !ok {
                matched = false;
                break;
            }
            end += hc.len_utf8();
        }
        if !matched {
            let _ = first;
            continue;
        }
        let prev = hay[..abs].chars().next_back();
        let next = hay[end..].chars().next();
        if before_ok(prev) && before_ok(next) {
            return Some((abs, end));
        }
    }
    None
}

fn replace_phrase_all(
    hay: &str,
    needle: &str,
    case_sensitive: bool,
    mut replacement: impl FnMut(&str) -> String,
) -> String {
    let mut out = String::with_capacity(hay.len());
    let mut cursor = 0usize;
    let mut guard = 0usize;
    while let Some((a, b)) = find_phrase_from(hay, needle, cursor, case_sensitive) {
        out.push_str(&hay[cursor..a]);
        out.push_str(&replacement(&hay[a..b]));
        cursor = b;
        guard += 1;
        if guard > 10_000 {
            break;
        }
    }
    out.push_str(&hay[cursor..]);
    out
}

// ---------------------------------------------------------------------------
// Voice commands and scratch-that
// ---------------------------------------------------------------------------

const CMD_NEW_LINE: &[&str] = &["yangi qator", "новая строка", "new line"];
const CMD_PARAGRAPH: &[&str] = &["abzas", "абзац", "new paragraph"];
const CMD_SCRATCH: &[&str] = &["oʻchirib tashla", "удали", "scratch that"];

fn replace_command_with(hay: &str, phrases: &[&str], replacement: &str) -> String {
    let mut s = hay.to_string();
    for phrase in phrases {
        s = replace_phrase_all(&s, phrase, false, |_| replacement.to_string());
    }
    s
}

fn remove_previous_sentence(s: &str, at: usize, cmd_end: usize) -> String {
    let before = &s[..at];
    let after = &s[cmd_end..];
    let trimmed = before.trim_end();
    // Drop punctuation that belonged to the phrase being scratched.
    let cut_trail = trimmed
        .trim_end_matches(|c: char| {
            matches!(
                c,
                '.' | '!' | '?' | '…' | ',' | ';' | ':' | '"' | ')' | ']' | '»'
            )
        })
        .trim_end();
    let kept = match cut_trail
        .char_indices()
        .rev()
        .find(|(_, c)| matches!(c, '.' | '!' | '?' | '…' | '\n'))
    {
        Some((idx, ch)) => &before[..idx + ch.len_utf8()],
        None => "",
    };
    let mut out = String::with_capacity(kept.len() + after.len());
    out.push_str(kept.trim_end_matches([' ', '\t']));
    let after_trim = after.trim_start_matches([' ', '\t']);
    if !out.is_empty()
        && !after_trim.is_empty()
        && !after_trim.starts_with(['.', ',', '!', '?', ';', ':', '\n'])
    {
        out.push(' ');
    }
    out.push_str(after_trim);
    out
}

/// Applies voice commands. `oʻchirib tashla` deletes the previous sentence.
pub fn apply_voice_commands(text: &str) -> String {
    let mut s = replace_command_with(text, CMD_NEW_LINE, "\n");
    s = replace_command_with(&s, CMD_PARAGRAPH, "\n\n");
    for phrase in CMD_SCRATCH {
        let mut guard = 0;
        while let Some((a, b)) = find_phrase_from(&s, phrase, 0, false) {
            s = remove_previous_sentence(&s, a, b);
            guard += 1;
            if guard > 1000 {
                break;
            }
        }
    }
    // Collapse whitespace around newlines produced by commands.
    let mut lines: Vec<String> = Vec::new();
    let mut buf = String::new();
    for c in s.chars() {
        if c == '\n' {
            lines.push(buf.trim().to_string());
            buf.clear();
        } else {
            buf.push(c);
        }
    }
    lines.push(buf.trim().to_string());
    let mut out = lines.join("\n");
    while out.contains("\n\n\n") {
        out = out.replace("\n\n\n", "\n\n");
    }
    out.trim_matches('\n').trim().to_string()
}

// ---------------------------------------------------------------------------
// Snippets and dictionary
// ---------------------------------------------------------------------------

pub fn apply_snippets(text: &str, snippets: &[Snippet]) -> String {
    let mut list: Vec<&Snippet> = snippets
        .iter()
        .filter(|s| !s.trigger.trim().is_empty())
        .collect();
    list.sort_by_key(|s| std::cmp::Reverse(s.trigger.chars().count()));
    let mut out = text.to_string();
    for sn in list {
        let trigger = normalize_input(&sn.trigger);
        if trigger.is_empty() {
            continue;
        }
        let expansion = sn.expansion.clone();
        out = replace_phrase_all(&out, &trigger, false, |_| expansion.clone());
    }
    out
}

pub fn apply_dictionary(text: &str, dictionary: &[DictionaryEntry]) -> String {
    let mut list: Vec<&DictionaryEntry> = dictionary
        .iter()
        .filter(|d| !d.from.trim().is_empty())
        .collect();
    list.sort_by_key(|d| std::cmp::Reverse(d.from.chars().count()));
    let mut out = text.to_string();
    for entry in list {
        let from = if entry.case_sensitive {
            entry.from.clone()
        } else {
            normalize_input(&entry.from)
        };
        let to = entry.to.clone();
        let mut case_sensitive = entry.case_sensitive;
        // Normalise apostrophes on both sides for case-insensitive entries.
        let needle = if case_sensitive {
            from
        } else {
            normalize_input(&from)
        };
        out = replace_phrase_all(&out, &needle, case_sensitive, |_| to.clone());
        let _ = &mut case_sensitive;
    }
    out
}

// ---------------------------------------------------------------------------
// Optional filler removal
// ---------------------------------------------------------------------------

const FILLERS: &[&str] = &[
    "ee", "eee", "em", "hmm", "mmm", "xoʻsh", "ээ", "эм", "хм", "ну",
];

pub fn remove_fillers(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for tok in text.split_whitespace() {
        let stripped = tok.trim_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '\'' | 'ʻ'));
        let lower = stripped.to_lowercase();
        if FILLERS.iter().any(|f| *f == lower) {
            continue;
        }
        out.push(tok.to_string());
    }
    out.join(" ")
}

// ---------------------------------------------------------------------------
// Foreign-word handling
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum Foreign {
    /// Russian word, already Cyrillic (quoted text, no suffix).
    RussianCyrillic(String),
    /// English word, kept in Latin (quoted text, no suffix).
    English(String),
}

fn is_cyrillic_char(c: char) -> bool {
    matches!(u32::from(c), 0x0400..=0x052F)
}

fn is_latin_letter(c: char) -> bool {
    c.is_alphabetic() && !is_cyrillic_char(c)
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || is_apostrophe(c) || c == '-'
}

fn has_cyrillic(s: &str) -> bool {
    s.chars().any(is_cyrillic_char)
}

/// Uzbek suffixes that may be attached to a quoted foreign stem.
const UZ_SUFFIXES: &[&str] = &[
    "laridan", "lariga", "larida", "lardan", "larga", "larni", "lari", "lar", "ning", "dagi",
    "gacha", "dek", "day", "cha", "chi", "dan", "tan", "ga", "ka", "qa", "da", "ta", "ni", "im",
    "ing", "imiz", "ingiz", "si", "miz", "ngiz", "d", "i",
];

fn is_uz_suffix(s: &str) -> bool {
    UZ_SUFFIXES.contains(&s)
}

/// Russian words that commonly appear in Uzbek mixed speech. Keys are Latin
/// transliterations used when the model writes the Russian word in Latin.
const RU_TRANSLIT: &[(&str, &str)] = &[
    ("voobshche", "вообще"),
    ("voobshem", "вообще"),
    ("voobshe", "вообще"),
    ("zato", "зато"),
    ("koroche", "короче"),
    ("karoche", "короче"),
    ("dazhe", "даже"),
    ("prosto", "просто"),
    ("tolko", "только"),
    ("mozhno", "можно"),
    ("nelzya", "нельзя"),
    ("konechno", "конечно"),
    ("pozhaluysta", "пожалуйста"),
    ("pozhaluista", "пожалуйста"),
    ("spasibo", "спасибо"),
    ("zdravstvuyte", "здравствуйте"),
    ("privet", "привет"),
    ("poka", "пока"),
    ("horosho", "хорошо"),
    ("ladno", "ладно"),
    ("ponyatno", "понятно"),
    ("znachit", "значит"),
    ("potomu", "потому"),
    ("navernoe", "наверное"),
    ("naprimer", "например"),
    ("takzhe", "также"),
    ("tozhe", "тоже"),
    ("uzhe", "уже"),
    ("eshe", "ещё"),
    ("seychas", "сейчас"),
    ("potom", "потом"),
    ("vsegda", "всегда"),
    ("nikogda", "никогда"),
    ("ochen", "очень"),
    ("sovsem", "совсем"),
    ("pryamo", "прямо"),
    ("kazhetsya", "кажется"),
    ("tipa", "типа"),
    ("blin", "блин"),
    ("chort", "чёрт"),
    ("kakoy", "какой"),
    ("kakaya", "какая"),
    ("takoy", "такой"),
    ("vot", "вот"),
    ("eto", "это"),
    ("kak", "как"),
    ("gde", "где"),
    ("kogda", "когда"),
    ("kuda", "куда"),
    ("pochemu", "почему"),
    ("zachem", "зачем"),
    ("skolko", "сколько"),
    ("hochesh", "хочешь"),
    ("hochu", "хочу"),
    ("nado", "надо"),
    ("nuzhno", "нужно"),
    ("budet", "будет"),
    ("bylo", "было"),
    ("davay", "давай"),
    ("smotri", "смотри"),
    ("slushay", "слушай"),
    ("govoryu", "говорю"),
    ("dumayu", "думаю"),
    ("rabota", "работа"),
    ("rabotaet", "работает"),
    ("delo", "дело"),
    ("vremya", "время"),
    ("dengi", "деньги"),
    ("cena", "цена"),
    ("skidka", "скидка"),
    ("zakaz", "заказ"),
    ("dostavka", "доставка"),
    ("oplata", "оплата"),
    ("vstrecha", "встреча"),
    ("zvonok", "звонок"),
    ("sozvon", "созвон"),
    ("direktor", "директор"),
    ("dokument", "документ"),
    ("ofis", "офис"),
    ("kompyuter", "компьютер"),
    ("telefon", "телефон"),
    ("problema", "проблема"),
    ("vopros", "вопрос"),
    ("otvet", "ответ"),
    ("davno", "давно"),
    ("segodnya", "сегодня"),
    ("zavtra", "завтра"),
    ("vchera", "вчера"),
    ("normalno", "нормально"),
    ("strashno", "страшно"),
    ("interesno", "интересно"),
    ("vazhno", "важно"),
    ("glavnoe", "главное"),
    ("veroyatno", "вероятно"),
    ("tochno", "точно"),
    ("deystvitelno", "действительно"),
    ("realno", "реально"),
];

/// Russian Cyrillic words recognised in Cyrillic output.
const RU_CYRILLIC: &[&str] = &[
    "вообще",
    "зато",
    "короче",
    "даже",
    "просто",
    "только",
    "можно",
    "нельзя",
    "конечно",
    "пожалуйста",
    "спасибо",
    "здравствуйте",
    "привет",
    "пока",
    "хорошо",
    "ладно",
    "понятно",
    "значит",
    "потому",
    "наверное",
    "например",
    "также",
    "тоже",
    "уже",
    "ещё",
    "сейчас",
    "потом",
    "всегда",
    "никогда",
    "очень",
    "совсем",
    "прямо",
    "кажется",
    "типа",
    "блин",
    "чёрт",
    "какой",
    "какая",
    "такой",
    "вот",
    "это",
    "как",
    "где",
    "когда",
    "куда",
    "почему",
    "зачем",
    "сколько",
    "хочешь",
    "хочу",
    "надо",
    "нужно",
    "будет",
    "было",
    "давай",
    "смотри",
    "слушай",
    "говорю",
    "думаю",
    "работа",
    "работает",
    "дело",
    "время",
    "деньги",
    "цена",
    "скидка",
    "заказ",
    "доставка",
    "оплата",
    "встреча",
    "звонок",
    "созвон",
    "директор",
    "документ",
    "офис",
    "компьютер",
    "телефон",
    "проблема",
    "вопрос",
    "ответ",
    "давно",
    "сегодня",
    "завтра",
    "вчера",
    "нормально",
    "страшно",
    "интересно",
    "важно",
    "главное",
    "вероятно",
    "точно",
    "действительно",
    "реально",
    "нет",
];

/// Common English words/phrases worth quoting in Uzbek mixed speech.
const EN_WORDS: &[&str] = &[
    "the",
    "and",
    "or",
    "not",
    "is",
    "are",
    "was",
    "were",
    "be",
    "to",
    "of",
    "in",
    "on",
    "at",
    "for",
    "with",
    "from",
    "by",
    "about",
    "this",
    "that",
    "these",
    "those",
    "it",
    "we",
    "you",
    "they",
    "i",
    "my",
    "your",
    "our",
    "their",
    "have",
    "has",
    "had",
    "do",
    "does",
    "did",
    "can",
    "will",
    "would",
    "should",
    "could",
    "may",
    "might",
    "must",
    "hello",
    "hi",
    "bye",
    "sorry",
    "please",
    "thanks",
    "thank",
    "ok",
    "okay",
    "yes",
    "no",
    "meeting",
    "deadline",
    "project",
    "presentation",
    "report",
    "feedback",
    "schedule",
    "task",
    "email",
    "mail",
    "online",
    "offline",
    "website",
    "site",
    "app",
    "application",
    "update",
    "download",
    "upload",
    "file",
    "folder",
    "password",
    "login",
    "logout",
    "account",
    "backup",
    "server",
    "client",
    "bug",
    "fix",
    "feature",
    "release",
    "deploy",
    "code",
    "laptop",
    "charger",
    "headphones",
    "screen",
    "battery",
    "google",
    "youtube",
    "telegram",
    "instagram",
    "facebook",
    "zoom",
    "chrome",
    "windows",
    "android",
    "linux",
    "wifi",
    "internet",
    "browser",
    "message",
    "chat",
    "video",
    "photo",
    "printer",
    "scanner",
    "keyboard",
    "mouse",
    "phone",
    "tablet",
    "smartphone",
    "software",
    "hardware",
    "startup",
    "business",
    "manager",
    "director",
    "office",
    "team",
    "call",
    "check",
    "plan",
    "review",
    "inbox",
    "follow",
    "up",
    "stay",
    "tuned",
    "soon",
    "today",
    "tomorrow",
];

fn translit_case(src: &str, lower_ru: &str) -> String {
    let mut out = String::new();
    let mut first = true;
    for c in lower_ru.chars() {
        if first && src.chars().next().is_some_and(|x| x.is_uppercase()) {
            out.extend(c.to_uppercase());
        } else {
            out.push(c);
        }
        first = false;
    }
    out
}

/// Tries to split a Latin token into a foreign stem and an attached Uzbek suffix.
fn split_suffix(lower: &str, stem_len: usize, original_len: usize) -> Option<String> {
    // ASCII stems and Uzbek suffixes are all single-byte, so byte lengths line up
    // for the tokens we deal with here.
    if stem_len > lower.len() || original_len < lower.len() {
        return None;
    }
    let rest = &lower[stem_len..];
    if rest.is_empty() {
        return Some(String::new());
    }
    if is_uz_suffix(rest) {
        Some(rest.to_string())
    } else {
        None
    }
}

fn english_heuristic(lower: &str) -> bool {
    if lower.chars().count() < 3 {
        return false;
    }
    if lower.contains('w') {
        return true;
    }
    let chars: Vec<char> = lower.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if *c == 'c' && chars.get(i + 1) != Some(&'h') {
            return true;
        }
    }
    const SUFFIXES: &[&str] = &[
        "tion", "sion", "ness", "ment", "able", "ible", "ally", "ing", "ship", "ware", "cast",
    ];
    SUFFIXES.iter().any(|sfx| lower.ends_with(sfx))
}

fn detect_foreign_latin(core: &str) -> Option<(Foreign, String)> {
    let lower = core.to_lowercase();
    let chars_len = lower.chars().count();
    if chars_len < 2 {
        return None;
    }
    // All stems in the two lexicons are ASCII, so byte slices of the original
    // core line up whenever the token is ASCII (the common case).
    let original_stem = |stem_len: usize| -> String {
        if core.is_ascii() && stem_len <= core.len() {
            core[..stem_len].to_string()
        } else {
            // Fall back to the lowercase stem for non-ASCII prefixes.
            lower.chars().take(stem_len).collect()
        }
    };
    // 1. Russian Latin transliteration (examples: voobshche, zato, koroche, dazhe).
    for (key, ru) in RU_TRANSLIT {
        if lower == *key {
            return Some((
                Foreign::RussianCyrillic(translit_case(core, ru)),
                String::new(),
            ));
        }
        if lower.starts_with(key) && lower.len() > key.len() {
            if let Some(suffix) = split_suffix(&lower, key.len(), core.len()) {
                return Some((Foreign::RussianCyrillic(translit_case(core, ru)), suffix));
            }
        }
    }
    // 2. English lexicon (exact or stem + Uzbek suffix).
    for word in EN_WORDS {
        if lower == *word {
            return Some((Foreign::English(original_stem(word.len())), String::new()));
        }
        if lower.starts_with(word) && lower.len() > word.len() {
            if let Some(suffix) = split_suffix(&lower, word.len(), core.len()) {
                return Some((Foreign::English(original_stem(word.len())), suffix));
            }
        }
    }
    // 3. Orthographic English heuristic (w, c not in ch, common suffixes).
    if english_heuristic(&lower) {
        return Some((Foreign::English(core.to_string()), String::new()));
    }
    None
}

fn is_russian_cyrillic(core: &str) -> bool {
    let lower = core.to_lowercase();
    RU_CYRILLIC.iter().any(|w| *w == lower)
}

fn strip_quotes(s: &str) -> String {
    s.chars().filter(|c| *c != '"').collect()
}

fn localize_word(token: &str, script: UzbekScript) -> String {
    let chars: Vec<(usize, char)> = token.char_indices().collect();
    if chars.is_empty() {
        return String::new();
    }
    let mut start = 0usize;
    while start < chars.len() && !is_word_char(chars[start].1) {
        start += 1;
    }
    let mut end = chars.len();
    while end > start && !is_word_char(chars[end - 1].1) {
        end -= 1;
    }
    if start >= end {
        return token.to_string();
    }
    let p_start = chars[start].0;
    let p_end = if end < chars.len() {
        chars[end].0
    } else {
        token.len()
    };
    let prefix_raw = &token[..p_start];
    let core = &token[p_start..p_end];
    let suffix_raw = &token[p_end..];
    let prefix = strip_quotes(prefix_raw);
    let suffix = strip_quotes(suffix_raw);
    let prefix = prefix.as_str();
    let suffix = suffix.as_str();

    if !core.chars().any(|c| c.is_alphabetic()) {
        return token.to_string();
    }
    let cyr = has_cyrillic(core);
    let lat = core.chars().any(is_latin_letter);

    if cyr && lat {
        // Mixed script inside one token: treat the whole token as foreign and
        // keep it wrapped; this is rare and safer than mangling either side.
        if script == UzbekScript::Cyrillic {
            // Keep Latin foreign part quoted, Cyrillic part untouched.
            let mut out = String::new();
            out.push_str(prefix);
            let mut run = String::new();
            let mut run_lat = false;
            let flush = |run: &mut String, run_lat: bool, out: &mut String| {
                if run.is_empty() {
                    return;
                }
                if run_lat {
                    out.push('"');
                    out.push_str(run);
                    out.push('"');
                } else {
                    out.push_str(run);
                }
                run.clear();
            };
            for c in core.chars() {
                let is_l = is_latin_letter(c);
                if !run.is_empty() && is_l != run_lat {
                    flush(&mut run, run_lat, &mut out);
                }
                run_lat = is_l;
                run.push(c);
            }
            flush(&mut run, run_lat, &mut out);
            out.push_str(suffix);
            return out;
        }
        return format!("{prefix}\"{core}\"{suffix}");
    }

    if cyr {
        // Cyrillic token.
        if script == UzbekScript::Cyrillic {
            if is_russian_cyrillic(core) {
                return format!("{prefix}\"{core}\"{suffix}");
            }
            return token.to_string();
        }
        // In Latin modes any Cyrillic word is Russian mixed speech.
        return format!("{prefix}\"{core}\"{suffix}");
    }

    if !lat {
        return token.to_string();
    }

    // Pure Latin token (Uzbek, English, or transliterated Russian).
    if let Some((foreign, uz_suffix)) = detect_foreign_latin(core) {
        let suffix_local = match script {
            UzbekScript::Cyrillic => latin_to_cyrillic(&uz_suffix),
            _ => uz_suffix,
        };
        let word = match foreign {
            Foreign::RussianCyrillic(ru) => ru,
            Foreign::English(en) => en,
        };
        return format!("{prefix}\"{word}\"{suffix_local}{suffix}");
    }

    let converted = match script {
        UzbekScript::LatinOld => core.to_string(),
        UzbekScript::LatinNew => latin_old_to_new(core),
        UzbekScript::Cyrillic => latin_to_cyrillic(core),
    };
    format!("{prefix}{converted}{suffix}")
}

fn localize_words(text: &str, script: UzbekScript) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut buf = String::new();
    for c in text.chars() {
        if c.is_whitespace() {
            if !buf.is_empty() {
                out.push_str(&localize_word(&buf, script));
                buf.clear();
            }
            out.push(c);
        } else {
            buf.push(c);
        }
    }
    if !buf.is_empty() {
        out.push_str(&localize_word(&buf, script));
    }
    out
}

/// Converts 1995 Uzbek Latin (oʻ/gʻ/sh/ch) to the 2026 alphabet (ö/ğ/ş/ç).
pub fn latin_old_to_new(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if (c == 'o' || c == 'O') && next == Some('ʻ') {
            out.push(if c == 'O' { 'Ö' } else { 'ö' });
            i += 2;
            continue;
        }
        if (c == 'g' || c == 'G') && next == Some('ʻ') {
            out.push(if c == 'G' { 'Ğ' } else { 'ğ' });
            i += 2;
            continue;
        }
        if (c == 's' || c == 'S') && matches!(next, Some('h' | 'H')) {
            out.push(if c == 'S' { 'Ş' } else { 'ş' });
            i += 2;
            continue;
        }
        if (c == 'c' || c == 'C') && matches!(next, Some('h' | 'H')) {
            out.push(if c == 'C' { 'Ç' } else { 'ç' });
            i += 2;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn cyr_single(c: char) -> Option<(char, char)> {
    Some(match c.to_ascii_lowercase() {
        'a' => ('а', 'А'),
        'b' => ('б', 'Б'),
        'd' => ('д', 'Д'),
        'e' => ('е', 'Е'),
        'f' => ('ф', 'Ф'),
        'g' => ('г', 'Г'),
        'h' => ('ҳ', 'Ҳ'),
        'i' => ('и', 'И'),
        'j' => ('ж', 'Ж'),
        'k' => ('к', 'К'),
        'l' => ('л', 'Л'),
        'm' => ('м', 'М'),
        'n' => ('н', 'Н'),
        'o' => ('о', 'О'),
        'p' => ('п', 'П'),
        'q' => ('қ', 'Қ'),
        'r' => ('р', 'Р'),
        's' => ('с', 'С'),
        't' => ('т', 'Т'),
        'u' => ('у', 'У'),
        'v' => ('в', 'В'),
        'x' => ('х', 'Х'),
        'y' => ('й', 'Й'),
        'z' => ('з', 'З'),
        'c' => ('ц', 'Ц'),
        'w' => ('в', 'В'),
        _ => return None,
    })
}

/// Converts Uzbek Latin text to Uzbek Cyrillic using standard orthography
/// rules (`oʻ`->ў, `gʻ`->ғ, `sh`->ш, `ch`->ч, `ya/yo/yu/ye` -> я/ё/ю/е,
/// tutuq belgisi -> ъ).
pub fn latin_to_cyrillic(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + 8);
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let up = c.is_uppercase();

        if (c == 'o' || c == 'O') && next == Some('ʻ') {
            out.push(if up { 'Ў' } else { 'ў' });
            i += 2;
            continue;
        }
        if (c == 'g' || c == 'G') && next == Some('ʻ') {
            out.push(if up { 'Ғ' } else { 'ғ' });
            i += 2;
            continue;
        }
        if (c == 's' || c == 'S') && matches!(next, Some('h' | 'H')) {
            out.push(if up { 'Ш' } else { 'ш' });
            i += 2;
            continue;
        }
        if (c == 'c' || c == 'C') && matches!(next, Some('h' | 'H')) {
            out.push(if up { 'Ч' } else { 'ч' });
            i += 2;
            continue;
        }
        if c == 'y' || c == 'Y' {
            if let Some(v) = next {
                let (lower, upper) = match v.to_ascii_lowercase() {
                    'a' => ('я', 'Я'),
                    'o' => ('ё', 'Ё'),
                    'u' => ('ю', 'Ю'),
                    'e' => ('е', 'Е'),
                    _ => ('\0', '\0'),
                };
                if lower != '\0' {
                    out.push(if up { upper } else { lower });
                    i += 2;
                    continue;
                }
            }
            out.push(if up { 'Й' } else { 'й' });
            i += 1;
            continue;
        }
        if is_apostrophe(c) || c == 'ʻ' {
            out.push('ъ');
            i += 1;
            continue;
        }
        if let Some((lo, hi)) = cyr_single(c) {
            out.push(if up { hi } else { lo });
            i += 1;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

/// Public helper for unit tests and tools: converts Latin Uzbek text to a
/// target script without foreign-word quoting.
pub fn convert_uzbek_script(text: &str, script: UzbekScript) -> String {
    let norm = normalize_input(text);
    match script {
        UzbekScript::LatinOld => norm,
        UzbekScript::LatinNew => latin_old_to_new(&norm),
        UzbekScript::Cyrillic => latin_to_cyrillic(&norm),
    }
}

// ---------------------------------------------------------------------------
// Spacing and sentence capitalisation
// ---------------------------------------------------------------------------

fn capitalize_sentences(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut start = true;
    let mut after_punct = false;
    let mut in_quotes = false;
    for c in s.chars() {
        if c == '\n' {
            out.push(c);
            start = true;
            after_punct = false;
            continue;
        }
        if c == '"' {
            in_quotes = !in_quotes;
            out.push(c);
            continue;
        }
        if c.is_whitespace() {
            if after_punct {
                start = true;
                after_punct = false;
            }
            out.push(c);
            continue;
        }
        if c.is_alphabetic() {
            if start && !in_quotes {
                out.extend(c.to_uppercase());
            } else {
                out.push(c);
            }
            start = false;
            after_punct = false;
            continue;
        }
        out.push(c);
        if matches!(c, '.' | '!' | '?' | '…') {
            after_punct = true;
        } else if c.is_alphanumeric() {
            start = false;
        }
    }
    out
}

fn normalize_spacing(text: &str) -> String {
    // Work line by line to keep newlines, then collapse spaces.
    let mut result_lines: Vec<String> = Vec::new();
    for raw_line in text.split('\n') {
        let mut line = collapse_spaces_line(raw_line);
        while line.contains(" ,") || line.contains(" .") {
            line = line.replace(" ,", ",").replace(" .", ".");
        }
        for (from, to) in [
            (" !", "!"),
            (" ?", "?"),
            (" ;", ";"),
            (" :", ":"),
            (" …", "…"),
        ] {
            line = line.replace(from, to);
        }
        result_lines.push(line.trim().to_string());
    }
    let mut out = result_lines.join("\n");
    while out.contains("\n\n\n") {
        out = out.replace("\n\n\n", "\n\n");
    }
    out.trim().to_string();
    capitalize_sentences(out.trim())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(script: UzbekScript) -> PipelineOptions {
        PipelineOptions {
            script,
            remove_fillers: false,
        }
    }

    #[test]
    fn apostrophe_normalisation() {
        assert_eq!(normalize_input("o'zbek g'oz o‘qish"), "oʻzbek gʻoz oʻqish");
        assert_eq!(normalize_input("ma'lumot"), "ma'lumot");
        assert_eq!(normalize_input("O‘ZBEKISTON"), "OʻZBEKISTON");
    }

    #[test]
    fn script_conversion_new_old_cyrillic() {
        assert_eq!(
            convert_uzbek_script("Oʻzbekiston Respublikasi", UzbekScript::LatinNew),
            "Özbekiston Respublikasi"
        );
        assert_eq!(
            convert_uzbek_script("shahar, choy, gʻoz, oʻqish", UzbekScript::LatinNew),
            "şahar, çoy, ğoz, öqiş"
        );
        assert_eq!(
            convert_uzbek_script("shahar, choy, gʻoz, oʻqish", UzbekScript::LatinOld),
            "shahar, choy, gʻoz, oʻqish"
        );
        assert_eq!(
            convert_uzbek_script("Oʻzbekiston Respublikasi", UzbekScript::Cyrillic),
            "Ўзбекистон Республикаси"
        );
        assert_eq!(
            convert_uzbek_script("shahar, choy, gʻoz, oʻqish", UzbekScript::Cyrillic),
            "шаҳар, чой, ғоз, ўқиш"
        );
        assert_eq!(
            convert_uzbek_script("yaxshi hayot yulduz yil ma'lumot", UzbekScript::Cyrillic),
            "яхши ҳаёт юлдуз йил маълумот"
        );
    }

    #[test]
    fn foreign_words_are_quoted_in_own_script() {
        let out = process(
            "Men bugun voobshche ishlamadim",
            &opts(UzbekScript::LatinNew),
            &[],
            &[],
        );
        assert_eq!(out, "Men bugun \"вообще\" işlamadim");
        let out = process("koroche zato dazhe", &opts(UzbekScript::LatinNew), &[], &[]);
        assert_eq!(out, "\"короче\" \"зато\" \"даже\"");
        let out = process(
            "Salom, вообще, yaxshi",
            &opts(UzbekScript::LatinNew),
            &[],
            &[],
        );
        assert_eq!(out, "Salom, \"вообще\", yaxşi");
        let out = process(
            "Salom, вообще, yaxshi",
            &opts(UzbekScript::Cyrillic),
            &[],
            &[],
        );
        assert_eq!(out, "Салом, \"вообще\", яхши");
        let out = process("meetingda deadline", &opts(UzbekScript::LatinNew), &[], &[]);
        assert_eq!(out, "\"meeting\"da \"deadline\"");
        let out = process("meetingda deadline", &opts(UzbekScript::Cyrillic), &[], &[]);
        assert_eq!(out, "\"meeting\"да \"deadline\"");
        let out = process("wifi ishlayapti", &opts(UzbekScript::LatinNew), &[], &[]);
        assert_eq!(out, "\"wifi\" işlayapti");
    }

    #[test]
    fn already_quoted_foreign_is_not_double_quoted() {
        let out = process("\"вообще\" yaxshi", &opts(UzbekScript::LatinOld), &[], &[]);
        assert_eq!(out, "\"вообще\" yaxshi");
    }

    #[test]
    fn voice_commands() {
        let o = opts(UzbekScript::LatinOld);
        assert_eq!(
            process("Salom dunyo yangi qator ikkinchi qator", &o, &[], &[]),
            "Salom dunyo\nIkkinchi qator"
        );
        assert_eq!(process("Salom abzas dunyo", &o, &[], &[]), "Salom\n\nDunyo");
        assert_eq!(
            process("Birinchi gap. Ikkinchi gap. Oʻchirib tashla", &o, &[], &[]),
            "Birinchi gap."
        );
        assert_eq!(process("Salom oʻchirib tashla", &o, &[], &[]), "");
        assert_eq!(
            process("Salom new line dunyo", &o, &[], &[]),
            "Salom\nDunyo"
        );
    }

    #[test]
    fn dictionary_and_snippets() {
        let dict = vec![
            DictionaryEntry {
                from: "sado".into(),
                to: "Sado".into(),
                case_sensitive: true,
            },
            DictionaryEntry {
                from: "aka".into(),
                to: "aka".into(),
                case_sensitive: false,
            },
        ];
        let sn = vec![Snippet {
            trigger: "mening manzilim".into(),
            expansion: "Toshkent shahri".into(),
        }];
        let o = opts(UzbekScript::LatinOld);
        assert_eq!(
            process("sado aka mening manzilim", &o, &dict, &sn),
            "Sado aka Toshkent shahri"
        );
        assert_eq!(process("sadolar", &o, &dict, &[]), "Sadolar");
    }

    #[test]
    fn filler_removal_is_opt_in() {
        let off = opts(UzbekScript::LatinOld);
        let on = PipelineOptions {
            script: UzbekScript::LatinOld,
            remove_fillers: true,
        };
        assert_eq!(
            process("ee salom xoʻsh dunyo", &off, &[], &[]),
            "Ee salom xoʻsh dunyo"
        );
        assert_eq!(
            process("ee salom xoʻsh dunyo", &on, &[], &[]),
            "Salom dunyo"
        );
    }

    #[test]
    fn punctuation_spacing_and_capitalisation() {
        let o = opts(UzbekScript::LatinOld);
        assert_eq!(
            process("salom   dunyo .   yaxshi ?", &o, &[], &[]),
            "Salom dunyo. Yaxshi?"
        );
        assert_eq!(process("bir.ikki", &o, &[], &[]), "Bir.ikki");
        assert_eq!(process("bir. Ikki", &o, &[], &[]), "Bir. Ikki");
    }
}
