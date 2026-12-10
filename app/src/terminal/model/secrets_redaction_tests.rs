use regex::Regex;

use super::*;

#[test]
fn test_merge_no_ranges() {
    let ranges: Vec<(SecretRange, SecretLevel)> = vec![];
    let result = merge_sorted_ranges_with_levels(ranges);
    assert_eq!(result, Vec::<(SecretRange, SecretLevel)>::new());
}

#[test]
fn test_merge_single_range() {
    let ranges: Vec<(SecretRange, SecretLevel)> = vec![(
        SecretRange {
            char_range: 0..5,
            byte_range: 0..5,
        },
        SecretLevel::User,
    )];
    let result = merge_sorted_ranges_with_levels(ranges);
    assert_eq!(
        result,
        vec![(
            SecretRange {
                char_range: 0..5,
                byte_range: 0..5,
            },
            SecretLevel::User
        )]
    );
}

#[test]
fn test_merge_non_overlapping_ranges() {
    let ranges = vec![
        (
            SecretRange {
                char_range: 0..3,
                byte_range: 0..3,
            },
            SecretLevel::User,
        ),
        (
            SecretRange {
                char_range: 5..8,
                byte_range: 5..8,
            },
            SecretLevel::User,
        ),
        (
            SecretRange {
                char_range: 10..15,
                byte_range: 10..15,
            },
            SecretLevel::Enterprise,
        ),
    ];
    let result = merge_sorted_ranges_with_levels(ranges);
    assert_eq!(
        result,
        vec![
            (
                SecretRange {
                    char_range: 0..3,
                    byte_range: 0..3,
                },
                SecretLevel::User
            ),
            (
                SecretRange {
                    char_range: 5..8,
                    byte_range: 5..8,
                },
                SecretLevel::User
            ),
            (
                SecretRange {
                    char_range: 10..15,
                    byte_range: 10..15,
                },
                SecretLevel::Enterprise
            )
        ]
    );
}

#[test]
fn test_merge_overlapping_ranges() {
    let ranges = vec![
        (
            SecretRange {
                char_range: 0..5,
                byte_range: 0..5,
            },
            SecretLevel::User,
        ),
        (
            SecretRange {
                char_range: 3..10,
                byte_range: 3..10,
            },
            SecretLevel::Enterprise,
        ),
    ];
    let result = merge_sorted_ranges_with_levels(ranges);
    assert_eq!(
        result,
        vec![(
            SecretRange {
                char_range: 0..10,
                byte_range: 0..10,
            },
            SecretLevel::Enterprise
        )]
    );
}

#[test]
fn test_merge_adjacent_ranges() {
    let ranges = vec![
        (
            SecretRange {
                char_range: 0..5,
                byte_range: 0..5,
            },
            SecretLevel::User,
        ),
        (
            SecretRange {
                char_range: 5..10,
                byte_range: 5..10,
            },
            SecretLevel::User,
        ),
    ];
    let result = merge_sorted_ranges_with_levels(ranges);
    assert_eq!(
        result,
        vec![(
            SecretRange {
                char_range: 0..10,
                byte_range: 0..10,
            },
            SecretLevel::User
        )]
    );
}

#[test]
fn test_merge_complex_merge() {
    let ranges = vec![
        (
            SecretRange {
                char_range: 1..3,
                byte_range: 1..3,
            },
            SecretLevel::User,
        ),
        (
            SecretRange {
                char_range: 2..5,
                byte_range: 2..5,
            },
            SecretLevel::Enterprise,
        ),
        (
            SecretRange {
                char_range: 6..8,
                byte_range: 6..8,
            },
            SecretLevel::User,
        ),
        (
            SecretRange {
                char_range: 7..10,
                byte_range: 7..10,
            },
            SecretLevel::Enterprise,
        ),
        (
            SecretRange {
                char_range: 12..15,
                byte_range: 12..15,
            },
            SecretLevel::User,
        ),
        (
            SecretRange {
                char_range: 14..18,
                byte_range: 14..18,
            },
            SecretLevel::User,
        ),
    ];
    let result = merge_sorted_ranges_with_levels(ranges);
    assert_eq!(
        result,
        vec![
            (
                SecretRange {
                    char_range: 1..5,
                    byte_range: 1..5,
                },
                SecretLevel::Enterprise
            ),
            (
                SecretRange {
                    char_range: 6..10,
                    byte_range: 6..10,
                },
                SecretLevel::Enterprise
            ),
            (
                SecretRange {
                    char_range: 12..18,
                    byte_range: 12..18,
                },
                SecretLevel::User
            )
        ]
    );
}

#[test]
fn test_merge_ranges_with_same_start() {
    let ranges = vec![
        (
            SecretRange {
                char_range: 1..5,
                byte_range: 1..5,
            },
            SecretLevel::User,
        ),
        (
            SecretRange {
                char_range: 1..3,
                byte_range: 1..3,
            },
            SecretLevel::User,
        ),
        (
            SecretRange {
                char_range: 1..4,
                byte_range: 1..4,
            },
            SecretLevel::Enterprise,
        ),
    ];
    let result = merge_sorted_ranges_with_levels(ranges);
    assert_eq!(
        result,
        vec![(
            SecretRange {
                char_range: 1..5,
                byte_range: 1..5,
            },
            SecretLevel::Enterprise
        )]
    );
}

#[test]
fn test_merge_ranges_with_same_end() {
    let ranges = vec![
        (
            SecretRange {
                char_range: 0..5,
                byte_range: 0..5,
            },
            SecretLevel::User,
        ),
        (
            SecretRange {
                char_range: 2..5,
                byte_range: 2..5,
            },
            SecretLevel::Enterprise,
        ),
        (
            SecretRange {
                char_range: 3..5,
                byte_range: 3..5,
            },
            SecretLevel::User,
        ),
    ];
    let result = merge_sorted_ranges_with_levels(ranges);
    assert_eq!(
        result,
        vec![(
            SecretRange {
                char_range: 0..5,
                byte_range: 0..5,
            },
            SecretLevel::Enterprise
        )]
    );
}

fn detected_ranges(text: &str, regexes: &SecretsRegex) -> Vec<SecretRange> {
    find_secrets_in_text_with_levels_using_regex(text, regexes)
        .into_iter()
        .map(|(range, _)| range)
        .collect()
}

#[test]
fn test_detect_secrets_no_regexes_configured() {
    let regexes = compile_secret_regexes([], []).expect("empty regex set compiles");
    let text = "foo warp-server-staging.firebaseapp.com bar";
    let detected_secrets = detected_ranges(text, &regexes);
    assert_eq!(detected_secrets, vec![]);
}

#[test]
fn test_detect_secrets_single_secret_custom() {
    // Set as user secret (enterprise secrets is empty)
    let regexes = compile_secret_regexes(
        [&Regex::new("ABCD").expect("Should be able to construct regex")],
        std::iter::empty(),
    )
    .expect("test secret regexes compile");

    let text = "foo ABCD bar";
    let detected_secrets = detected_ranges(text, &regexes);
    assert_eq!(
        detected_secrets,
        vec![SecretRange {
            char_range: 4..8,
            byte_range: 4..8,
        }]
    );
}

#[test]
fn test_detect_secrets_single_secret_custom_with_multibyte() {
    // Set a custom secret regex that matches a Chinese multibyte secret, e.g., "秘密"
    // Set as user secret (enterprise secrets is empty)
    let regexes = compile_secret_regexes(
        [&Regex::new("秘密").expect("Should be able to construct regex")],
        std::iter::empty(),
    )
    .expect("test secret regexes compile");

    let text = "foo 秘密 bar";
    let detected_secrets = detected_ranges(text, &regexes);

    // The Chinese secret "秘密" starts at character index 4 and ends at character index 6
    assert_eq!(
        detected_secrets,
        vec![SecretRange {
            char_range: 4..6,
            byte_range: 4..10, // multibyte chars take multiple bytes
        }]
    );
}

#[test]
fn test_detect_secrets_multiple_secrets() {
    // Set custom regexes to include patterns that would previously have been system defaults
    let regexes = compile_secret_regexes(
        [
            &Regex::new("ABCD").expect("Should be able to construct regex"),
            &Regex::new(r"\bghp_[A-Za-z0-9_]{36}\b").expect("Should be able to construct regex"),
            &Regex::new(r"\b([a-z0-9-]){1,30}(\.firebaseapp\.com)\b")
                .expect("Should be able to construct regex"),
            &Regex::new(r"\b(?:r|s)k_(test|live)_[0-9a-zA-Z]{24}\b")
                .expect("Should be able to construct regex"),
        ],
        std::iter::empty(),
    )
    .expect("test secret regexes compile");

    // Using custom secret, github token, firebase domain, and stripe key as secrets.
    let text = "ABCD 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 foo baz warp-server-staging.firebaseapp.com bar \n foo sk_live_4eC39HqLyjWDarjtT1zdp7dc qux foo";
    let detected_secrets = detected_ranges(text, &regexes);
    assert_eq!(
        detected_secrets,
        vec![
            SecretRange {
                char_range: 0..4,
                byte_range: 0..4,
            },
            SecretRange {
                char_range: 5..45,
                byte_range: 5..45,
            },
            SecretRange {
                char_range: 54..89,
                byte_range: 54..89,
            },
            SecretRange {
                char_range: 100..132,
                byte_range: 100..132,
            }
        ]
    );
}

#[test]
fn test_detect_secrets_case_sensitive() {
    // Set as user secret (enterprise secrets is empty)
    let regexes = compile_secret_regexes(
        [&Regex::new("ABCD").expect("Should be able to construct regex")],
        std::iter::empty(),
    )
    .expect("test secret regexes compile");

    // Should match exact case
    let text = "foo ABCD bar";
    let detected_secrets = detected_ranges(text, &regexes);
    assert_eq!(
        detected_secrets,
        vec![SecretRange {
            char_range: 4..8,
            byte_range: 4..8,
        }]
    );

    // Should not match different case
    let text = "foo abcd bar";
    let detected_secrets = detected_ranges(text, &regexes);
    assert_eq!(detected_secrets, vec![]);
}

#[test]
fn test_detect_secrets_case_insensitive_opt_in() {
    // Set as user secret with case-insensitive flag
    let regexes = compile_secret_regexes(
        [&Regex::new("(?i)ABCD").expect("Should be able to construct regex")],
        std::iter::empty(),
    )
    .expect("test secret regexes compile");

    // Should match both cases when case-insensitive flag is used
    let text = "foo ABCD bar abcd baz";
    let detected_secrets = detected_ranges(text, &regexes);
    assert_eq!(
        detected_secrets,
        vec![
            SecretRange {
                char_range: 4..8,
                byte_range: 4..8,
            },
            SecretRange {
                char_range: 13..17,
                byte_range: 13..17,
            }
        ]
    );
}

#[test]
fn test_detect_secrets_default_regex_case_sensitivity() {
    // Set user secret with a stripe-key like pattern, but enforce case sensitivity
    let regexes = compile_secret_regexes(
        [&Regex::new(r"\bsk_test_[0-9a-z]{24}\b").expect("Should be able to construct regex")],
        std::iter::empty(),
    )
    .expect("test secret regexes compile");

    // Only matches keys that use lowercase
    let text = "API keys: sk_test_abcdef123456789012345678 SK_TEST_ABCDEF123456789012345678";
    let detected_secrets = detected_ranges(text, &regexes);
    assert_eq!(
        detected_secrets,
        vec![SecretRange {
            char_range: 10..42,
            byte_range: 10..42,
        }]
    );

    // When we want case-insensitive matching, we explicitly use [A-Za-z]
    let regexes = compile_secret_regexes(
        [&Regex::new(r"\bsk_test_[0-9A-Za-z]{24}\b").expect("Should be able to construct regex")],
        std::iter::empty(),
    )
    .expect("test secret regexes compile");

    // Now matches both cases because of the explicit character class [A-Za-z]
    let text = "API keys: sk_test_abcdef123456789012345678 sk_test_ABCDEF123456789012345678";
    let detected_secrets = detected_ranges(text, &regexes);
    assert_eq!(
        detected_secrets,
        vec![
            SecretRange {
                char_range: 10..42,
                byte_range: 10..42,
            },
            SecretRange {
                char_range: 43..75,
                byte_range: 43..75,
            }
        ]
    );
}
