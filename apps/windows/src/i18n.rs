#![forbid(unsafe_code)]
//! Embedded UZ/RU/EN catalogs shared with Android (`packages/i18n/*.json`).

use std::collections::HashMap;
use std::sync::OnceLock;

const UZ_JSON: &str = include_str!("../../../packages/i18n/uz.json");
const RU_JSON: &str = include_str!("../../../packages/i18n/ru.json");
const EN_JSON: &str = include_str!("../../../packages/i18n/en.json");

type Catalog = HashMap<String, String>;
type Catalogs = (Catalog, Catalog, Catalog);

fn parse(json: &str) -> Catalog {
    serde_json::from_str(json).unwrap_or_default()
}

fn maps() -> &'static Catalogs {
    static MAPS: OnceLock<Catalogs> = OnceLock::new();
    MAPS.get_or_init(|| (parse(UZ_JSON), parse(RU_JSON), parse(EN_JSON)))
}

pub fn normalize_lang(lang: &str) -> &'static str {
    match lang.trim().to_ascii_lowercase().as_str() {
        "ru" => "ru",
        "en" => "en",
        _ => "uz",
    }
}

#[derive(Debug, Clone)]
pub struct I18n {
    pub lang: String,
}

impl I18n {
    pub fn new(lang: &str) -> Self {
        Self {
            lang: normalize_lang(lang).to_string(),
        }
    }

    pub fn set_lang(&mut self, lang: &str) {
        self.lang = normalize_lang(lang).to_string();
    }

    pub fn t(&self, key: &str) -> String {
        let (uz, ru, en) = maps();
        let map = match self.lang.as_str() {
            "ru" => ru,
            "en" => en,
            _ => uz,
        };
        map.get(key)
            .or_else(|| uz.get(key))
            .cloned()
            .unwrap_or_else(|| key.to_string())
    }

    pub fn lang_label(&self, code: &str) -> String {
        match code {
            "uz" => self.t("lang_uz"),
            "ru" => self.t("lang_ru"),
            "en" => self.t("lang_en"),
            other => other.to_string(),
        }
    }
}
