use fuzzy_match::FuzzyMatchResult;
use repo_metadata::RepoMetadataModel;
use repo_metadata::repositories::DetectedRepositories;
use warpui::{App, SingletonEntity};

use super::super::search_item::FileSearchResult;
use super::FileSearchModel;

#[cfg(test)]
mod file_search_model_tests {
    use super::*;

    #[test]
    fn test_file_search_model_creation() {
        App::test((), |app| async move {
            app.add_singleton_model(|_| DetectedRepositories::default());
            app.add_singleton_model(RepoMetadataModel::new);
            app.add_singleton_model(FileSearchModel::new);
            // Verify the singleton was registered and is accessible
            app.read(|app| {
                let _model = FileSearchModel::as_ref(app);
            });
        });
    }

    #[test]
    fn test_fuzzy_match_path_empty_query() {
        let result = FileSearchModel::fuzzy_match_path("src/main.rs", "");

        assert!(result.is_some());
        let match_result = result.unwrap();
        assert_eq!(match_result.score, 0);
        assert!(match_result.matched_indices.is_empty());
    }

    #[test]
    fn test_fuzzy_match_path_whitespace_only_query() {
        let result = FileSearchModel::fuzzy_match_path("src/main.rs", "   ");

        assert!(result.is_some());
        let match_result = result.unwrap();
        assert_eq!(match_result.score, 0);
        assert!(match_result.matched_indices.is_empty());
    }

    #[test]
    fn test_fuzzy_match_path_simple_filename_match() {
        let result = FileSearchModel::fuzzy_match_path("src/main.rs", "main");

        assert!(result.is_some());
        let match_result = result.unwrap();
        assert!(match_result.score > 0);
        assert!(!match_result.matched_indices.is_empty());

        // Should match characters in "main" within "src/main.rs"
        let expected_indices = vec![4, 5, 6, 7]; // positions of 'm', 'a', 'i', 'n'
        assert_eq!(match_result.matched_indices, expected_indices);
    }

    #[test]
    fn test_fuzzy_match_path_exact_filename_match() {
        let result = FileSearchModel::fuzzy_match_path("src/main.rs", "main");

        assert!(result.is_some());
        let match_result = result.unwrap();
        // Exact filename matches should get a large score boost
        assert!(match_result.score >= 5000);
    }

    #[test]
    fn test_fuzzy_match_path_case_insensitive() {
        let result = FileSearchModel::fuzzy_match_path("src/Main.rs", "main");

        assert!(result.is_some());
        let match_result = result.unwrap();
        assert!(match_result.score > 0);
        assert!(!match_result.matched_indices.is_empty());
    }

    #[test]
    fn test_fuzzy_match_path_partial_match() {
        let result = FileSearchModel::fuzzy_match_path("src/components/button.tsx", "btn");

        assert!(result.is_some());
        let match_result = result.unwrap();
        assert!(match_result.score > 0);
        // Should match 'b', 't' from "button"
        assert!(match_result.matched_indices.len() >= 2);
    }

    #[test]
    fn test_fuzzy_match_path_no_match() {
        let result = FileSearchModel::fuzzy_match_path("src/main.rs", "xyz");

        assert!(result.is_none());
    }

    #[test]
    fn test_fuzzy_match_path_multi_term_search() {
        let result = FileSearchModel::fuzzy_match_path("src/components/button.tsx", "comp btn");

        assert!(result.is_some());
        let match_result = result.unwrap();
        assert!(match_result.score > 0);
        // Should match characters from both "comp" and "btn"
        assert!(match_result.matched_indices.len() >= 6);
    }

    #[test]
    fn test_fuzzy_match_path_multi_term_partial_match() {
        let result = FileSearchModel::fuzzy_match_path("src/components/button.tsx", "comp xyz");

        assert!(result.is_none());
    }

    #[test]
    fn test_fuzzy_match_path_wildcard_patterns() {
        // Test * wildcard for file extension
        let result = FileSearchModel::fuzzy_match_path("src/main.rs", "*.rs");
        assert!(result.is_some());

        // Test * wildcard for filename
        let result = FileSearchModel::fuzzy_match_path("src/main.rs", "main*");
        assert!(result.is_some());

        // Test ? wildcard for single character
        let result = FileSearchModel::fuzzy_match_path("src/main.rs", "main.?s");
        assert!(result.is_some());

        // Test patterns that should not match
        let result = FileSearchModel::fuzzy_match_path("src/main.rs", "*.tsx");
        assert!(result.is_none());
    }

    #[test]
    fn test_should_skip_overly_broad_query() {
        // Single wildcards should be skipped
        assert!(FileSearchModel::should_skip_overly_broad_query("*"));
        assert!(FileSearchModel::should_skip_overly_broad_query("?"));
        assert!(FileSearchModel::should_skip_overly_broad_query("  *  "));

        // Consecutive wildcards should be skipped
        assert!(FileSearchModel::should_skip_overly_broad_query("**"));
        assert!(FileSearchModel::should_skip_overly_broad_query("*?"));
        assert!(FileSearchModel::should_skip_overly_broad_query("?*"));
        assert!(FileSearchModel::should_skip_overly_broad_query("??"));

        // Valid queries should not be skipped
        assert!(!FileSearchModel::should_skip_overly_broad_query("main"));
        assert!(!FileSearchModel::should_skip_overly_broad_query("*.rs"));
        assert!(!FileSearchModel::should_skip_overly_broad_query("src/main"));
        assert!(!FileSearchModel::should_skip_overly_broad_query("a*b"));
    }

    #[test]
    fn test_contents_args_keeps_folders_by_default() {
        // The default (directory-inclusive) path is used by callers like the
        // AI context menu and must keep folders in the traversal.
        let args = FileSearchModel::contents_args("src", true, |_| Some("src/main.rs".into()));
        assert!(args.include_folders);

        let empty = FileSearchModel::contents_args("", true, |_| Some("src/main.rs".into()));
        assert!(empty.include_folders);
    }

    #[test]
    fn test_contents_args_excludes_folders_for_file_only_search() {
        let args = FileSearchModel::contents_args("src", false, |_| Some("src/main.rs".into()));
        assert!(!args.include_folders);

        let empty = FileSearchModel::contents_args("", false, |_| Some("src/main.rs".into()));
        assert!(!empty.include_folders);
    }

    #[test]
    fn test_filename_prioritization() {
        // Filename matches should score higher than path matches
        let filename_match =
            FileSearchModel::fuzzy_match_path("long/path/to/test.rs", "test").unwrap();
        let path_match =
            FileSearchModel::fuzzy_match_path("test/path/to/other.rs", "test").unwrap();

        // Filename match should have higher score due to 2x multiplier
        assert!(filename_match.score > path_match.score);
    }

    #[test]
    fn test_path_with_extension_exact_match() {
        let result = FileSearchModel::fuzzy_match_path("src/test.rs", "test");

        assert!(result.is_some());
        let match_result = result.unwrap();
        // Should get exact match bonus even with extension
        assert!(match_result.score >= 5000);
    }
}

#[cfg(test)]
mod file_search_item_tests {
    use super::*;
}

#[cfg(test)]
mod strip_absolute_path_prefix_tests {
    use std::path::{Path, PathBuf};

    use super::*;

    /// Builds an absolute path from the given components, using the platform's
    /// root (`/` on Unix, `C:\` on Windows).  This ensures the constructed
    /// path is treated as absolute by `Path::is_absolute` on both platforms.
    fn abs_path(components: &[&str]) -> String {
        let mut path = PathBuf::new();
        #[cfg(windows)]
        path.push(r"C:\");
        #[cfg(unix)]
        path.push("/");
        for component in components {
            path.push(component);
        }
        path.to_string_lossy().into_owned()
    }

    /// Builds a relative path using the platform's native separator, so tests
    /// can compare against `strip_prefix` output without hardcoding `/` or `\`.
    fn rel_path(components: &[&str]) -> String {
        components
            .iter()
            .collect::<PathBuf>()
            .to_string_lossy()
            .into_owned()
    }
}

#[cfg(test)]
mod integration_tests {
    use super::*;
}
