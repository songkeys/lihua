//! What goes to Microsoft: letters on their way out, and drafts.

use std::time::Duration;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use lihua_core::{
    compose::Outgoing,
    mime::{File, lighten},
};
use reqwest::{
    Method, RequestBuilder,
    header::{CONTENT_LENGTH, CONTENT_TYPE},
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::time::{Instant, sleep};

use super::{
    client::{Client, Fault, PATIENCE, STEADY},
    letters::Said,
};
use crate::{
    net::{Error, Result},
    smtp::Failure,
};

/// A letter that is larger than this goes there in pieces: Microsoft takes 4 MB at
/// once, and on the way it grows by a third. So does a file, but no smaller one.
const ONE_PIECE: usize = 3 << 20;
/// How much of a file is a piece. Microsoft wants a multiple of 320 KB.
const PIECE: usize = 10 * (320 << 10);

/// For whatever comes before the letter itself is on its way.
impl From<Fault> for Failure {
    fn from(fault: Fault) -> Failure {
        match fault {
            Fault::No(no) if no.may_pass() => Failure::Waits(no.into()),
            fault => Error::from(fault).into(),
        }
    }
}

impl Client<'_> {
    pub async fn deliver(&self, mail: &Outgoing) -> Result<(), Failure> {
        // This is where Microsoft reads whom else it goes to. The others do not get to
        // see it.
        let hidden = match &*mail.hidden {
            [] => String::new(),
            hidden => format!("Bcc: {}\r\n", hidden.join(",\r\n ")),
        };
        let raw = [hidden.as_bytes(), &mail.raw].concat();
        if raw.len() <= ONE_PIECE {
            return self.send_off(self.mime("/me/sendMail", &raw), raw.len()).await;
        }
        // There nobody takes it for a draft that waits for its author.
        let letter = format!("/me/messages/{}", self.put("outbox", &raw).await?.id);
        // Microsoft wants to be told that there is nothing more to say.
        let last = self.request(Method::POST, &format!("{letter}/send")).header(CONTENT_LENGTH, 0);
        let left = self.send_off(last, raw.len()).await;
        if matches!(left, Err(Failure::Waits(_) | Failure::NotSent(_))) {
            self.forget(&letter).await;
        }
        left
    }

    /// Once Microsoft has all of a letter, only the answer to this tells whether it has
    /// left.
    async fn send_off(&self, last: RequestBuilder, size: usize) -> Result<(), Failure> {
        self.token().await?;
        let (since, patience) = (Instant::now(), Duration::from_secs(600 + size as u64 / 20_000));
        loop {
            return match self.once(&last, patience).await {
                Ok(_) => Ok(()),
                Err(Fault::No(no)) if no.is_vague() => Err(Failure::Unsure(no.into())),
                Err(Fault::No(no)) if no.may_pass() && since.elapsed() + no.pause < PATIENCE => {
                    sleep(no.pause).await;
                    continue;
                }
                Err(Fault::Other(error @ Error::Lost(..))) => Err(Failure::Unsure(error)),
                Err(fault) => Err(fault.into()),
            };
        }
    }

    fn mime(&self, path: &str, raw: &[u8]) -> RequestBuilder {
        self.request(Method::POST, path).header(CONTENT_TYPE, "text/plain").body(STANDARD.encode(raw))
    }

    /// Puts a letter that was not sent into a folder, and says what became of it.
    pub async fn put(&self, folder: &str, raw: &[u8]) -> Result<Said, Fault> {
        let (rest, files) = lighten(raw, ONE_PIECE);
        // If the connection breaks before all of it is there, half a letter is left.
        // In the trash nobody takes that for a whole one.
        let first = if files.is_empty() { folder } else { "deleteditems" };
        let put: Said = self.ask(self.mime(&format!("/me/mailFolders/{first}/messages"), &rest)).await?;
        if files.is_empty() {
            return Ok(put);
        }
        let path = format!("/me/messages/{}", put.id);
        let whole = async {
            for file in &files {
                self.attach(&path, file).await?;
            }
            self.post(&format!("{path}/move"), &json!({ "destinationId": folder })).await
        };
        let whole = whole.await;
        if whole.is_err() {
            self.forget(&path).await;
        }
        whole
    }

    /// Nobody has any use for half a letter, or for one that has not left and is put
    /// there again the next time.
    async fn forget(&self, letter: &str) {
        let _: Result<Value, Fault> = self.ask(self.request(Method::DELETE, letter)).await;
    }

    async fn attach(&self, letter: &str, file: &File) -> Result<(), Fault> {
        let to = format!("{letter}/attachments");
        if file.data.len() < ONE_PIECE {
            let file = json!({
                "@odata.type": "#microsoft.graph.fileAttachment",
                "name": file.name,
                "contentType": file.mime,
                "contentBytes": STANDARD.encode(&file.data),
                "isInline": file.inline,
                "contentId": file.content_id,
            });
            // Else it says all of the file again.
            let put = self.prefer(Method::POST, &to, &format!("{STEADY}, return=minimal")).json(&file);
            return self.ask::<Value>(put).await.map(drop);
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Session {
            upload_url: String,
        }
        let about = json!({ "AttachmentItem": {
            "attachmentType": "file",
            "name": file.name,
            "contentType": file.mime,
            "size": file.data.len(),
            "isInline": file.inline,
            "contentId": file.content_id,
        } });
        let Session { upload_url } = self.post(&format!("{to}/createUploadSession"), &about).await?;
        let mut sent = 0;
        for piece in file.data.chunks(PIECE) {
            let range = format!("bytes {sent}-{}/{}", sent + piece.len() - 1, file.data.len());
            self.upload(&upload_url, range, piece).await?;
            sent += piece.len();
        }
        Ok(())
    }
}
