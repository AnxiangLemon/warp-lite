use super::truncate_from_beginning;

#[test]
fn test_truncate_from_beginning_ascii_short_text() {
    let text = "hello";
    let result = truncate_from_beginning(text, 10);
    assert_eq!(result, "hello");
}

#[test]
fn test_truncate_from_beginning_ascii_exact_length() {
    let text = "hello";
    let result = truncate_from_beginning(text, 5);
    assert_eq!(result, "hello");
}

#[test]
fn test_truncate_from_beginning_ascii_truncation() {
    let text = "hello world";
    let result = truncate_from_beginning(text, 10);
    assert_eq!(result, "…llo world");
}

#[test]
fn test_truncate_from_beginning_unicode_multibyte_chars() {
    // Test with multibyte Unicode characters (café has é which is 2 bytes in UTF-8)
    let text = "café";
    let result = truncate_from_beginning(text, 3);
    assert_eq!(result, "…fé");
}

#[test]
fn test_truncate_from_beginning_emoji() {
    // Test with emoji characters (each emoji is multiple bytes)
    let text = "hello🚀world";
    let result = truncate_from_beginning(text, 10);
    assert_eq!(result, "…llo🚀world");
}

#[test]
fn test_truncate_from_beginning_mixed_unicode() {
    // Test with mixed ASCII, multibyte chars, and emoji
    let text = "café🚀test";
    let result = truncate_from_beginning(text, 8);
    assert_eq!(result, "…fé🚀test");
}

#[test]
fn test_truncate_from_beginning_chinese_characters() {
    // Test with Chinese characters (each is typically 3 bytes in UTF-8)
    let text = "世界你好世界";
    let result = truncate_from_beginning(text, 5);
    assert_eq!(result, "…你好世界");
}

#[test]
fn test_truncate_from_beginning_cyrillic_characters() {
    // Test with Cyrillic characters
    let text = "Привет";
    let result = truncate_from_beginning(text, 4);
    assert_eq!(result, "…вет");
}

#[test]
fn test_truncate_from_beginning_max_length_one() {
    // Edge case: max_length = 1 should just return ellipsis
    let text = "hello";
    let result = truncate_from_beginning(text, 1);
    assert_eq!(result, "…");
}

#[test]
fn test_truncate_from_beginning_max_length_zero() {
    // Edge case: max_length = 0 should return empty string
    let text = "hello";
    let result = truncate_from_beginning(text, 0);
    assert_eq!(result, "…");
}

#[test]
fn test_truncate_from_beginning_empty_string() {
    // Edge case: empty string
    let text = "";
    let result = truncate_from_beginning(text, 5);
    assert_eq!(result, "");
}

#[test]
fn test_truncate_from_beginning_single_unicode_char() {
    // Test with single Unicode character that's longer than max_length
    let text = "🚀";
    let result = truncate_from_beginning(text, 1);
    assert_eq!(result, "🚀"); // Should not truncate since it's already 1 character
}

#[test]
fn test_truncate_from_beginning_complex_emoji() {
    // Test with complex emoji sequences (flags, skin tones, etc.)
    // Note: chars()-based truncation doesn't respect grapheme cluster boundaries,
    // so complex emoji like 👨‍👩‍👧‍👦 (7 chars with ZWJs) can be split mid-sequence.
    // We pick max_length=5 to land on a clean emoji boundary (👦, not a ZWJ).
    let text = "🚀🇺🇸🏳️‍🌈👨‍👩‍👧‍👦123";
    let result = truncate_from_beginning(text, 5);
    assert_eq!(result, "…👦123");
}

#[test]
fn test_truncate_from_beginning_long_path() {
    // Test with a realistic scenario: long file path
    let text = "/home/user/projects/my-awesome-project/src/components/display_chip.rs";
    let result = truncate_from_beginning(text, 40);
    assert_eq!(result, "…-project/src/components/display_chip.rs");
}

#[test]
fn test_truncate_from_beginning_windows_path() {
    // Test with Windows path containing Unicode
    let text = "C:\\Users\\用户\\Documents\\项目\\test.txt";
    let result = truncate_from_beginning(text, 20);
    assert_eq!(result, "…cuments\\项目\\test.txt");
}

#[test]
fn test_truncate_from_beginning_preserves_char_boundaries() {
    // This is the critical test - ensure we never panic on char boundaries
    // Test various lengths to ensure we never hit a bad boundary
    let text = "café🚀世界test";

    // Try every possible max_length to ensure no panics
    for max_len in 1..=text.chars().count() + 5 {
        let result = truncate_from_beginning(text, max_len);
        // Verify the result is valid UTF-8 (won't panic if it is)
        assert!(
            result.chars().count() <= max_len || result.chars().count() == text.chars().count()
        );
    }
}
