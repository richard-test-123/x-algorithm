/// Utility functions for candidate pipeline

/// Extract the short type name from a full type path
/// Example: "my_crate::module::MyType" -> "MyType"
pub fn short_type_name(full_name: &str) -> &'static str {
    let leaked = full_name.split("::").last().unwrap_or(full_name);
    Box::leak(leaked.to_string().into_boxed_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_short_type_name() {
        assert_eq!(short_type_name("my_crate::module::MyType"), "MyType");
        assert_eq!(short_type_name("SimpleType"), "SimpleType");
    }
}
