use axum::{
    Json,
    http::{
        HeaderValue, StatusCode,
        header::{CONTENT_TYPE, WWW_AUTHENTICATE},
    },
    response::{IntoResponse, Response},
};
use lihua_core::{Error, Problem};
use lihua_sync::protocol::Refusal;
use tracing::error;

/// Why a request was not done.
#[derive(Debug)]
pub enum Failure {
    /// It came without a token that is good here.
    NoToken,
    /// Somebody new, where that takes an invitation.
    Uninvited,
    /// Too many tries to sign in to one mailbox.
    Slower,
    /// The feed has never said where the device goes on from.
    StartOver,
    TooLarge,
    /// A mail server, or the way to it.
    Mail(Problem),
    NotFound(String),
    Refused(String),
    /// Something is wrong with this server. What, is only for its log.
    Ours(String),
}

impl From<Error> for Failure {
    fn from(error: Error) -> Failure {
        match error {
            Error::Refused(why) => Failure::Refused(why),
            Error::NotFound(_) => Failure::NotFound(error.to_string()),
            Error::Database(_) | Error::Io(_) | Error::Json(_) => Failure::Ours(error.to_string()),
        }
    }
}

impl From<lihua_sync::Error> for Failure {
    fn from(error: lihua_sync::Error) -> Failure {
        match error {
            lihua_sync::Error::Store(error) => error.into(),
            error => Failure::Mail(Problem::from(&error)),
        }
    }
}

impl From<Problem> for Failure {
    fn from(problem: Problem) -> Failure {
        Failure::Mail(problem)
    }
}

impl From<std::io::Error> for Failure {
    fn from(error: std::io::Error) -> Failure {
        Failure::Ours(error.to_string())
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let (status, detail) = match &self {
            Failure::NoToken => (StatusCode::UNAUTHORIZED, "sign in first"),
            Failure::Uninvited => (StatusCode::FORBIDDEN, "this server takes new people by invitation only"),
            Failure::Slower => (StatusCode::TOO_MANY_REQUESTS, "too many tries; wait a minute"),
            Failure::StartOver => (StatusCode::GONE, "start over: this server cannot say what is new since then"),
            Failure::TooLarge => (StatusCode::PAYLOAD_TOO_LARGE, "the file is too large"),
            Failure::Mail(problem) => (StatusCode::UNPROCESSABLE_ENTITY, &*problem.text),
            Failure::NotFound(what) => (StatusCode::NOT_FOUND, &**what),
            Failure::Refused(why) => (StatusCode::BAD_REQUEST, &**why),
            Failure::Ours(why) => {
                error!("{why}");
                (StatusCode::INTERNAL_SERVER_ERROR, "something went wrong on the server")
            }
        };
        let mut refusal = Refusal {
            status: status.as_u16(),
            title: status.canonical_reason().unwrap_or_default().to_owned(),
            detail: detail.to_owned(),
            kind: None,
            host: None,
            said: None,
        };
        if let Failure::Mail(Problem { kind, host, said, .. }) = self {
            refusal = Refusal { kind: Some(kind.to_string()), host, said, ..refusal };
        }
        let mut response = (status, Json(refusal)).into_response();
        let headers = response.headers_mut();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/problem+json"));
        if status == StatusCode::UNAUTHORIZED {
            headers.insert(WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        }
        response
    }
}
