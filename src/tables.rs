use crate::definitions::{Disambiguation, HeuristicRule};
use crate::{DetectedLanguage, Language, LanguageType};

pub(crate) struct Index<T: 'static>(&'static [(&'static str, T)]);

impl<T: Copy> Index<T> {
    pub(crate) fn get(&self, key: &str) -> Option<T> {
        self.0
            .binary_search_by_key(&key, |&(name, _)| name)
            .ok()
            .map(|pos| self.0[pos].1)
    }
}

pub(crate) fn detected(id: usize) -> DetectedLanguage {
    DetectedLanguage::from(&LANGUAGES[id])
}

impl Index<&[usize]> {
    pub(crate) fn languages(&self, key: &str) -> Vec<DetectedLanguage> {
        self.get(key)
            .unwrap_or_default()
            .iter()
            .copied()
            .map(detected)
            .collect()
    }
}

include!("generated.rs");
