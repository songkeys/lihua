use axum::{
    Json,
    http::{
        HeaderValue, StatusCode,
        header::{CONTENT_TYPE, WWW_AUTHENTICATE},
    },
    response::{IntoResponse, Response},
};
use lihua_core::{Error, Problem, ProblemKind};
use lihua_sync::protocol::Refusal;
use tracing::error;

/// Why a request was not done.
#[derive(Debug)]
pub enum Failure {
    /// It came without a token that is good here.
    NoToken,
    /// Somebody new, where that takes an invitation.
    Uninvited,
    /// A code that is good for nothing, or not any more.
    WrongCode,
    /// Too many tries to sign in, to one mailbox or from one address.
    Slower,
    /// Somebody's mail is here already, so that of a computer cannot move here.
    LivesHere,
    /// Somebody has this mailbox here, but it signs nobody in.
    Shut,
    /// There is no mail here for this mailbox, though the user has been here
    /// before, or it is still on its way from a computer.
    Stranger,
    /// A computer with another version wants to move its mail here.
    OtherVersion,
    /// The feed has never said where the device goes on from.
    StartOver,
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
            Failure::NoToken => (StatusCode::UNAUTHORIZED, "this server does not know you; sign in first"),
            Failure::Uninvited => (StatusCode::FORBIDDEN, "this server takes new people by invitation only"),
            Failure::WrongCode => (StatusCode::FORBIDDEN, "this code is not good, or not any more; make a new one"),
            Failure::Slower => (StatusCode::TOO_MANY_REQUESTS, "too many tries; wait a minute"),
            Failure::LivesHere => (StatusCode::CONFLICT, "this server has the mail of this mailbox already"),
            Failure::Shut => (StatusCode::FORBIDDEN, "this mailbox is here, but signing in with it is not allowed"),
            Failure::Stranger => (StatusCode::FORBIDDEN, "there is no mail here for this mailbox yet"),
            Failure::OtherVersion => {
                (StatusCode::CONFLICT, "this server runs another version of Lihua; both have to be the same")
            }
            Failure::StartOver => (StatusCode::GONE, "start over: this server cannot say what is new since then"),
            Failure::Mail(problem) => (StatusCode::UNPROCESSABLE_ENTITY, &*problem.text),
            Failure::NotFound(what) => (StatusCode::NOT_FOUND, &**what),
            Failure::Refused(why) => (StatusCode::BAD_REQUEST, &**why),
            Failure::Ours(why) => {
                error!("{why}");
                (StatusCode::INTERNAL_SERVER_ERROR, "something went wrong on the server")
            }
        };
        let kind = match &self {
            Failure::NoToken => Some(ProblemKind::SignedOut),
            Failure::Uninvited => Some(ProblemKind::Uninvited),
            Failure::WrongCode => Some(ProblemKind::WrongCode),
            Failure::Slower => Some(ProblemKind::TooOften),
            Failure::LivesHere => Some(ProblemKind::LivesThere),
            Failure::Shut => Some(ProblemKind::Shut),
            Failure::Stranger => Some(ProblemKind::Stranger),
            Failure::OtherVersion => Some(ProblemKind::OtherVersion),
            Failure::Mail(problem) => Some(problem.kind),
            _ => None,
        };
        let (title, detail) = (status.canonical_reason().unwrap_or_default().to_owned(), detail.to_owned());
        let (host, said) = match self {
            Failure::Mail(Problem { host, said, .. }) => (host, said),
            _ => (None, None),
        };
        let refusal =
            Refusal { status: status.as_u16(), title, detail, kind: kind.map(|kind| kind.to_string()), host, said };
        let mut response = (status, Json(refusal)).into_response();
        let headers = response.headers_mut();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/problem+json"));
        if status == StatusCode::UNAUTHORIZED {
            headers.insert(WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        }
        response
    }
}
