mod test_popular {
    use linguist::definitions::LANGUAGES;
    use linguist::{is_popular, popular_languages};

    #[test]
    fn popular_languages_are_known_languages() {
        let popular = popular_languages();
        assert!(popular.len() >= 20, "popular.yml lists ~25 languages");
        for lang in &popular {
            assert!(
                LANGUAGES.iter().any(|known| known.name == lang.name),
                "{} is not in languages.yml",
                lang.name
            );
            assert!(is_popular(lang.name));
        }
    }

    #[test]
    fn popular_languages_sorted_ignoring_case() {
        let names: Vec<String> = popular_languages()
            .iter()
            .map(|lang| lang.name.to_lowercase())
            .collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted);
    }

    #[test]
    fn is_popular_matches_exact_names() {
        assert!(is_popular("Rust"));
        assert!(is_popular("C++"));
        assert!(is_popular("Shell"));
        assert!(
            !is_popular("rust"),
            "names are case-sensitive, like language names"
        );
        assert!(!is_popular("COBOL"));
        assert!(!is_popular(""));
    }
}
