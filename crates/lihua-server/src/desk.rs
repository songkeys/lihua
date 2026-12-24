use std::sync::Arc;

use tokio::{sync::Mutex, task::spawn_blocking};

use crate::failure::Failure;

/// A database that one request works with at a time, away from the threads
/// that all requests share.
pub struct Desk<T>(Arc<Mutex<Option<T>>>);

impl<T: Send + 'static> Desk<T> {
    pub fn new(database: T) -> Desk<T> {
        Desk(Arc::new(Mutex::new(Some(database))))
    }

    pub async fn with<R: Send + 'static>(
        &self,
        work: impl FnOnce(&mut T) -> lihua_core::Result<R> + Send + 'static,
    ) -> Result<R, Failure> {
        let mut database = self.0.clone().lock_owned().await;
        away(move || Ok(work(database.as_mut().ok_or(Failure::NoToken)?)?)).await
    }

    /// Lets go of the database for good. Whoever comes after that is told that
    /// they have no business here.
    pub async fn close(&self) {
        self.0.lock().await.take();
    }
}

/// Does what takes its time on a thread of its own.
pub async fn away<R: Send + 'static>(work: impl FnOnce() -> Result<R, Failure> + Send + 'static) -> Result<R, Failure> {
    spawn_blocking(work).await.unwrap_or_else(|panic| Err(Failure::Ours(panic.to_string())))
}
