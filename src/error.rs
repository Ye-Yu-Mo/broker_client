//! Unified error type for the broker clients.

use std::fmt;

use serde_json::Value;

/// Convenience result alias used across the crate.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors that can occur while talking to either server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Low-level connection/protocol failure.
    Transport(String),
    /// Request timed out.
    Timeout,
    /// HTTP response with a non-2xx status that could not be mapped to an API error.
    Http {
        /// HTTP status code.
        status: u16,
        /// Raw response body (possibly empty).
        body: String,
    },
    /// Server-side API error, including TW and A-share error envelopes.
    Api {
        /// Server error code (string in both documented formats).
        code: String,
        /// Human-readable message.
        message: String,
        /// Extra structured detail.
        detail: Value,
        /// HTTP status when this API error came from a non-2xx response.
        /// `None` means the error came from an application-level envelope.
        status: Option<u16>,
    },
    /// JSON decoding failed.
    Decode {
        /// Raw body that failed to decode.
        body: String,
        /// Human-readable serde error.
        source: String,
    },
    /// WebSocket related error.
    WebSocket(String),
    /// Invalid URL or URL composition error.
    InvalidUrl(String),
    /// Client-side validation failed before a request was sent.
    InvalidRequest(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Transport(msg) => write!(f, "transport error: {msg}"),
            Error::Timeout => f.write_str("request timed out"),
            Error::Http { status, body } => {
                write!(f, "http error {status}: {body}")
            }
            Error::Api {
                code,
                message,
                detail,
                ..
            } => {
                write!(f, "api error {code}: {message} (detail: {detail})")
            }
            Error::Decode { body, source } => {
                write!(f, "failed to decode response: {source}; body: {body}")
            }
            Error::WebSocket(msg) => write!(f, "websocket error: {msg}"),
            Error::InvalidUrl(url) => write!(f, "invalid url: {url}"),
            Error::InvalidRequest(msg) => write!(f, "invalid request: {msg}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<reqwest::Error> for Error {
    fn from(value: reqwest::Error) -> Self {
        if value.is_timeout() {
            Error::Timeout
        } else {
            Error::Transport(value.to_string())
        }
    }
}

impl From<serde_json::Error> for Error {
    fn from(value: serde_json::Error) -> Self {
        Error::Decode {
            body: String::new(),
            source: value.to_string(),
        }
    }
}

/// Unified, transport-independent error classification (M12 / D206).
///
/// [`Error::class`] maps every error variant and server error code/status onto
/// one of these 13 classes so consumers can drive retry/reconciliation
/// decisions consistently across the A, TW and FT clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorClass {
    /// Request was rejected by client-side or server-side validation.
    Validation,
    /// Authentication failed or a token expired.
    Authentication,
    /// Caller lacks permission (for example live writes not approved).
    Permission,
    /// Target resource does not exist.
    NotFound,
    /// Idempotency key conflicts with an existing record.
    IdempotencyConflict,
    /// A limit (rate, position, daily cap, ...) was exceeded.
    LimitExceeded,
    /// Order routing failed.
    RouteError,
    /// Rate limited; safe to retry with backoff.
    RateLimited,
    /// Server-side error (HTTP 5xx or `server_error` code).
    ServerError,
    /// Request timed out; outcome is ambiguous.
    Timeout,
    /// Low-level transport failure; outcome is ambiguous.
    Transport,
    /// Response decoding failed; outcome is ambiguous.
    Decode,
    /// Unclassified error; outcome is ambiguous.
    Unknown,
}

impl ErrorClass {
    /// Returns the snake_case wire/logging name of this class.
    pub fn as_str(&self) -> &'static str {
        match self {
            ErrorClass::Validation => "validation",
            ErrorClass::Authentication => "authentication",
            ErrorClass::Permission => "permission",
            ErrorClass::NotFound => "not_found",
            ErrorClass::IdempotencyConflict => "idempotency_conflict",
            ErrorClass::LimitExceeded => "limit_exceeded",
            ErrorClass::RouteError => "route_error",
            ErrorClass::RateLimited => "rate_limited",
            ErrorClass::ServerError => "server_error",
            ErrorClass::Timeout => "timeout",
            ErrorClass::Transport => "transport",
            ErrorClass::Decode => "decode",
            ErrorClass::Unknown => "unknown",
        }
    }
}

fn class_from_status(status: u16) -> ErrorClass {
    match status {
        400 => ErrorClass::Validation,
        401 => ErrorClass::Authentication,
        403 => ErrorClass::Permission,
        404 => ErrorClass::NotFound,
        409 => ErrorClass::IdempotencyConflict,
        422 => ErrorClass::RouteError,
        429 => ErrorClass::RateLimited,
        500..=599 => ErrorClass::ServerError,
        _ => ErrorClass::Unknown,
    }
}

fn class_from_api_code(code: &str) -> Option<ErrorClass> {
    match code.to_ascii_lowercase().as_str() {
        "validation_error" | "invalid_request" => Some(ErrorClass::Validation),
        "auth_error" | "unauthorized" | "token_expire" => Some(ErrorClass::Authentication),
        "write_not_approved" | "forbidden" => Some(ErrorClass::Permission),
        "not_found" => Some(ErrorClass::NotFound),
        "idempotency_conflict" => Some(ErrorClass::IdempotencyConflict),
        "limit_exceeded" => Some(ErrorClass::LimitExceeded),
        "route_error" => Some(ErrorClass::RouteError),
        "rate_limited" => Some(ErrorClass::RateLimited),
        _ => None,
    }
}

impl Error {
    /// Creates a [`Error::Decode`] preserving the raw body.
    pub fn decode(body: String, source: serde_json::Error) -> Self {
        Error::Decode {
            body,
            source: source.to_string(),
        }
    }

    /// Classifies this error into a transport-independent [`ErrorClass`].
    ///
    /// `Error::Api` prefers the server error code (case-insensitive) and falls
    /// back to the HTTP status when the code is unknown or absent. This never
    /// changes the error itself; it is purely a classification view.
    pub fn class(&self) -> ErrorClass {
        match self {
            Error::InvalidRequest(_) => ErrorClass::Validation,
            Error::Timeout => ErrorClass::Timeout,
            Error::Transport(_) => ErrorClass::Transport,
            Error::Decode { .. } => ErrorClass::Decode,
            Error::Http { status, .. } => class_from_status(*status),
            Error::Api { code, status, .. } => class_from_api_code(code)
                .or_else(|| status.map(class_from_status))
                .unwrap_or(ErrorClass::Unknown),
            Error::WebSocket(_) | Error::InvalidUrl(_) => ErrorClass::Unknown,
        }
    }

    /// Returns true for errors that are safe to retry for idempotent GETs.
    ///
    /// Write requests (submit/cancel/replace) are never retried automatically;
    /// this flag is advisory and follows [`Error::class`].
    pub fn is_retryable(&self) -> bool {
        matches!(
            self.class(),
            ErrorClass::Timeout
                | ErrorClass::Transport
                | ErrorClass::RateLimited
                | ErrorClass::ServerError
        )
    }

    /// Returns true when the outcome of the request is uncertain and the caller
    /// should reconcile by querying with the original idempotency key.
    pub fn is_ambiguous(&self) -> bool {
        matches!(
            self.class(),
            ErrorClass::Timeout
                | ErrorClass::Transport
                | ErrorClass::Decode
                | ErrorClass::ServerError
                | ErrorClass::Unknown
        )
    }

    /// Returns true when the error definitely means the request did not take
    /// effect (the negation of [`Error::is_ambiguous`]).
    pub fn is_definite(&self) -> bool {
        !self.is_ambiguous()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::Error;

    #[test]
    fn timeout_display_is_explicit() {
        assert_eq!(Error::Timeout.to_string(), "request timed out");
    }

    #[test]
    fn http_error_keeps_status_and_body() {
        let err = Error::Http {
            status: 404,
            body: "not found".to_owned(),
        };
        assert_eq!(err.to_string(), "http error 404: not found");
        assert!(matches!(
            err,
            Error::Http { status: 404, body } if body == "not found"
        ));
    }

    #[test]
    fn api_error_keeps_code_message_detail() {
        let err = Error::Api {
            code: "ORDER_NOT_FOUND".to_owned(),
            message: "missing".to_owned(),
            detail: json!({"id": "x"}),
            status: None,
        };
        assert!(err.to_string().contains("ORDER_NOT_FOUND"));
    }

    #[test]
    fn invalid_request_is_not_retryable_and_has_clear_message() {
        let err = Error::InvalidRequest("replace must set new_price and/or new_quantity".into());
        assert!(err.to_string().contains("invalid request"));
        assert!(!err.is_retryable());
    }

    #[test]
    fn retryable_api_statuses_are_identified() {
        for status in [429, 500, 503] {
            assert!(
                Error::Api {
                    code: "error".into(),
                    message: "busy".into(),
                    detail: serde_json::Value::Null,
                    status: Some(status),
                }
                .is_retryable(),
                "HTTP {status} API errors must be retryable"
            );
        }
        assert!(
            !Error::Api {
                code: "error".into(),
                message: "bad request".into(),
                detail: serde_json::Value::Null,
                status: Some(400),
            }
            .is_retryable()
        );
        assert!(
            !Error::Api {
                code: "error".into(),
                message: "application error".into(),
                detail: serde_json::Value::Null,
                status: None,
            }
            .is_retryable()
        );
    }

    #[test]
    fn retryable_statuses_are_identified() {
        assert!(Error::Timeout.is_retryable());
        assert!(Error::Transport("boom".into()).is_retryable());
        assert!(
            Error::Http {
                status: 429,
                body: String::new()
            }
            .is_retryable()
        );
        assert!(
            Error::Http {
                status: 503,
                body: String::new()
            }
            .is_retryable()
        );
        assert!(
            !Error::Http {
                status: 401,
                body: String::new()
            }
            .is_retryable()
        );
        assert!(
            !Error::Api {
                code: "X".into(),
                message: "y".into(),
                detail: serde_json::Value::Null,
                status: None
            }
            .is_retryable()
        );
    }
}
