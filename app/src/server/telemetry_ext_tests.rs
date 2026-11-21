use chrono::Utc;
use serde_json::json;
use warpui::telemetry::{Event, EventPayload};

use super::*;

// AWS-style access key example used in tests; matches `AWS_ACCESS_ID` in
// `DEFAULT_REGEXES_WITH_NAMES`. The example value is the standard one used in
// AWS documentation and is not a real key.
const AWS_KEY: &str = "AKIAIOSFODNN7EXAMPLE";

/// Constructs a minimal `Event` with a `NamedEvent` payload for testing.
fn make_named_event(value: serde_json::Value, contains_ugc: bool) -> Event {
    let now = Utc::now();
    Event {
        payload: EventPayload::NamedEvent {
            user_id: None,
            anonymous_id: "anon".to_string(),
            name: "TestEvent".into(),
            value: Some(value),
        },
        session_created_at: now,
        timestamp: now,
        contains_ugc,
    }
}
