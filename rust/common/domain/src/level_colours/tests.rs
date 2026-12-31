//! Translated from tests/test_colour_scheme.py and tests/test_submitted_to.py.

use super::*;

#[test]
fn the_legend_follows_the_scheme() {
    let keys = |scheme: ColourScheme| {
        let kinds = scheme.kinds().iter();
        kinds.map(|kind| kind.key()).collect::<Vec<_>>()
    };
    assert!(keys(ColourScheme::None).is_empty());
    assert_eq!(keys(ColourScheme::Submitted), ["pending", "pending_other"]);
    let expected = ["n0", "n1", "n2", "pending", "pending_other"];
    assert_eq!(keys(ColourScheme::default()), expected);
    let expected = ["pm1", "pm2", "pm3", "pm4", "pending", "pending_other"];
    assert_eq!(keys(ColourScheme::Hcai), expected);
}

#[test]
fn what_is_a_colour() {
    assert!(is_colour("#1f4a9A"));
    for wrong in ["", "#", "1f4a9a", "#1f4a9", "#1f4a9g", "rood; x", "#é123"] {
        assert!(!is_colour(wrong), "{wrong}");
    }
}
