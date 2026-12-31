//! Translated from tests/test_ai_advice.py: `TestLaptopLimits`, `TestModelChoice` and
//! `TestFitsTheModel`, as far as they are about the settings.

use super::*;
use crate::ai::testing::Kept;

#[test]
fn the_defaults_suit_the_laptop() {
    let settings = Kept::default();
    let limits = LaptopLimits::stored(&settings, 8);
    let expected = LaptopLimits {
        threads: 7,
        material: MaterialSize::Much,
        unloads: false,
        wait_minutes: 15,
    };
    assert_eq!(limits, expected);
    assert_eq!(LaptopLimits::stored(&settings, 1).threads, 1);
    assert_eq!(ollama_url(&settings), "http://127.0.0.1:11434");
    assert_eq!(default_model(&settings), RECOMMENDED_MODEL);
}

#[test]
fn what_is_saved_is_used() {
    let settings = Kept::default();
    let limits = LaptopLimits {
        threads: 2,
        material: MaterialSize::Little,
        unloads: true,
        wait_minutes: 30,
    };
    limits.save(&settings).unwrap();
    assert_eq!(LaptopLimits::stored(&settings, 8), limits);
    assert_eq!(limits.wait(), Duration::from_secs(1800));
    assert_eq!(
        limits.about(),
        "2 kernen, 8192 tokens, daarna uit het geheugen"
    );
    // The database came from a larger laptop.
    let larger = LaptopLimits {
        threads: 16,
        ..limits
    };
    larger.save(&settings).unwrap();
    assert_eq!(LaptopLimits::stored(&settings, 8).threads, 8);
}

#[test]
fn a_value_that_cannot_be_is_the_default_one() {
    let settings = Kept::default();
    for (key, wrong) in [
        (THREADS, "0"),
        (MATERIAL, "alles"),
        (WAIT, "61"),
        (WAIT, "x"),
    ] {
        settings.set_setting(key, wrong).unwrap();
        let limits = LaptopLimits::stored(&settings, 8);
        let used = (limits.threads, limits.material, limits.wait_minutes);
        assert_eq!(used, (7, MaterialSize::Much, 15), "{key}");
    }
}

#[test]
fn says_what_helps_when_it_is_too_much() {
    let limits = |material| LaptopLimits {
        threads: 1,
        material,
        unloads: false,
        wait_minutes: 15,
    };
    let normal = limits(MaterialSize::Normal).too_large_message();
    assert!(normal.contains("instelling Normaal") && normal.contains("Kies Veel"));
    assert!(
        !limits(MaterialSize::Much)
            .too_large_message()
            .contains("Kies Veel")
    );
}

#[test]
fn names_that_ollama_can_download() {
    for name in ["gemma4:e4b", "llama3", "hf.co/iemand/model-7b:Q4_K_M"] {
        assert!(is_model_name(name), "{name}");
    }
    let long = "a".repeat(101);
    for name in ["", ":x", "x:", "-x", "a b", "a;rm", "a:b:c", &long] {
        assert!(!is_model_name(name), "{name}");
    }
}
