use crate::compositor::{DEFAULT_URL, normalize_navigation_input};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntentRoute {
    Navigate(String),
    CommandStats,
    CommandClearInactive,
    CommandHome,
}

pub fn resolve_intent(raw: &str) -> IntentRoute {
    let trimmed = raw.trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "nova:stats" => IntentRoute::CommandStats,
        "nova:clear" => IntentRoute::CommandClearInactive,
        "nova:google" | "nova:home" => IntentRoute::CommandHome,
        _ => {
            if trimmed.is_empty() {
                IntentRoute::Navigate(DEFAULT_URL.to_owned())
            } else {
                IntentRoute::Navigate(normalize_navigation_input(trimmed))
            }
        }
    }
}
