#[test]
fn data_profiles_cannot_escape_the_application_directory() {
    for profile in [
        "",
        ".",
        "..",
        "../other",
        r"..\other",
        "C:\\other",
        "/tmp",
        "a/b",
        "a\\b",
    ] {
        assert!(!super::valid_data_profile(profile), "{profile:?}");
    }
}

#[test]
fn data_profiles_accept_bounded_portable_names() {
    assert!(super::valid_data_profile("Startup-before_20261031"));
    assert!(super::valid_data_profile(&"a".repeat(64)));
    assert!(!super::valid_data_profile(&"a".repeat(65)));
}
