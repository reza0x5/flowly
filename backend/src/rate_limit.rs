use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use crate::errors::AppError;

const MAX_ATTEMPTS: u32 = 10;
const WINDOW: Duration = Duration::from_secs(15 * 60);
const MAX_TRACKED: usize = 10_000;

/// Limits password guesses per email.
// ponytail: in-memory and per email, so a restart resets it and a stranger can
// block new logins for a known email. Add client IPs once a trusted proxy
// header is configurable.
#[derive(Default)]
pub struct LoginLimiter(Mutex<HashMap<String, (Instant, u32)>>);

impl LoginLimiter {
    /// Counts an attempt before the password is checked, so parallel guesses
    /// cannot slip past the limit.
    pub fn attempt(&self, email: &str, now: Instant) -> Result<(), AppError> {
        let mut attempts = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if attempts.len() >= MAX_TRACKED {
            attempts.retain(|_, (start, _)| now.duration_since(*start) < WINDOW);
            if attempts.len() >= MAX_TRACKED {
                attempts.clear();
            }
        }
        let entry = attempts.entry(email.to_string()).or_insert((now, 0));
        if now.duration_since(entry.0) >= WINDOW {
            *entry = (now, 0);
        }
        if entry.1 >= MAX_ATTEMPTS {
            return Err(AppError::TooManyRequests(
                "Too many login attempts, try again in 15 minutes".to_string(),
            ));
        }
        entry.1 += 1;
        Ok(())
    }

    pub fn reset(&self, email: &str) {
        let mut attempts = self.0.lock().unwrap_or_else(|e| e.into_inner());
        attempts.remove(email);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_after_the_limit_until_the_window_ends() {
        let limiter = LoginLimiter::default();
        let now = Instant::now();
        for _ in 0..MAX_ATTEMPTS {
            assert!(limiter.attempt("a", now).is_ok());
        }
        assert!(limiter.attempt("a", now).is_err());
        assert!(limiter.attempt("b", now).is_ok());
        assert!(limiter.attempt("a", now + WINDOW).is_ok());
        for _ in 1..MAX_ATTEMPTS {
            limiter.attempt("a", now + WINDOW).unwrap();
        }
        limiter.reset("a");
        assert!(limiter.attempt("a", now + WINDOW).is_ok());
    }
}
