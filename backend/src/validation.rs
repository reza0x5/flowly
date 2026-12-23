use crate::errors::AppError;

const MAX_NAME_CHARS: usize = 100;

pub fn invalid(field: &str, message: &str) -> AppError {
    AppError::Validation {
        message: message.to_string(),
        details: Some(serde_json::json!({ "field": field })),
    }
}

pub fn validate_name(name: &str) -> Result<&str, AppError> {
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > MAX_NAME_CHARS
        || name.chars().any(char::is_control)
    {
        return Err(invalid("name", "Name must be 1 to 100 characters"));
    }
    Ok(name)
}
