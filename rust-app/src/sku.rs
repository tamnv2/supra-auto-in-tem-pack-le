//! Pure watch-list operations. Persistence, timestamp types and Windows atomic
//! replacement are intentionally deferred; never write real user data in tests.
use std::collections::{BTreeMap, BTreeSet};

pub fn normalize(code: &str) -> String {
    code.trim().to_ascii_uppercase()
}
pub fn valid(code: &str) -> bool {
    let code = normalize(code);
    (1..=50).contains(&code.len()) && code.bytes().all(|b|
        b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// Existing watched codes only. Ignore blank or conflicting product names.
pub fn learned_names<'a, 'b>(
    watched_codes: impl IntoIterator<Item = &'a str>,
    matches: impl IntoIterator<Item = (&'b str, &'b str)>,
) -> BTreeMap<String, String> {
    let watched: BTreeSet<_> = watched_codes.into_iter().map(normalize).collect();
    let mut names: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (sku, product_name) in matches {
        let sku = normalize(sku);
        let name = product_name.trim();
        if watched.contains(&sku) && !name.is_empty() {
            names.entry(sku).or_default().insert(name.to_owned());
        }
    }
    names.into_iter().filter_map(|(sku, values)| {
        if values.len() == 1 {
            values.into_iter().next().map(|name| (sku, name))
        } else {
            None
        }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalized_codes_and_validation() {
        assert_eq!(normalize(" sku_123 "), "SKU_123");
        assert!(valid(" sku-1 "));
        assert!(!valid(""));
        assert!(!valid("SKU 1"));
    }
    #[test]
    fn names_only_for_watched_codes() {
        let result = learned_names(["A1", "B2"], [("a1", " Product "), ("A1", "Product"),
            ("B2", "  "), ("C3", "Other")]);
        assert_eq!(result.len(), 1);
        assert_eq!(result.get("A1").map(String::as_str), Some("Product"));
    }
    #[test]
    fn conflicting_names_are_not_learned() {
        let result = learned_names(["A1"], [("A1", "One"), ("a1", "Two")]);
        assert!(result.is_empty());
    }
}
