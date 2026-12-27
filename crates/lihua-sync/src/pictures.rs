//! Pictures from the web: what a letter has only an address for, and how a
//! stranger's server is asked for one.

use std::path::PathBuf;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use imagesize::ImageType;
use lihua_core::{DraftFile, Store};
use percent_encoding::percent_decode_str;
use reqwest::{Client, Url, header::REFERER};

use crate::{
    block_on,
    net::{self, Error, Result},
};

/// The most that is read of a picture that somebody wants to have, in bytes.
const LARGEST: usize = 32 << 20;
/// Many servers have nothing at all for a client that they do not know.
pub const PHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_6 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like \
                         Gecko) Version/18.6 Mobile/15E148 Safari/604.1";

/// Has a picture as a file, for a while, that the page of a letter shows from an
/// address on the web, or that is written out in its address.
pub fn fetch_picture(dir: impl Into<PathBuf>, address: &str) -> Result<DraftFile> {
    let store = Store::open(dir)?;
    if let Some(here) = store.picture(address) {
        return Ok(here);
    }
    let picture = match address.strip_prefix("data:") {
        Some(written) => written.split_once(";base64,").and_then(|(_, picture)| STANDARD.decode(picture).ok()),
        None => {
            let client = net::outside()?.user_agent(PHONE).build();
            let client = client.map_err(|e| Error::Insecure(address.into(), e.to_string()))?;
            // The page asks for it that way too.
            let address = address.replacen("http://", "https://", 1);
            block_on(ask(&client, &address, None, LARGEST)).and_then(|answer| answer.body)
        }
    };
    let host = || Url::parse(address).ok().and_then(|url| url.host_str().map(str::to_owned)).unwrap_or_default();
    let picture = picture.filter(|picture| picture.len() < LARGEST);
    let known = picture.as_deref().and_then(|picture| Some((picture, kind(picture)?)));
    let (picture, kind) = known.ok_or_else(|| Error::Unreachable(host(), 443))?;
    Ok(store.keep_picture(address, &name(address, kind), picture)?)
}

/// What a picture is called that is of this `kind`: as at its address, unless
/// that says nothing to anybody.
fn name(address: &str, kind: &str) -> String {
    let url = Url::parse(address).ok().filter(|url| url.has_host());
    let last = url.as_ref().and_then(|url| url.path_segments()?.next_back()).unwrap_or_default();
    let last = percent_decode_str(last).decode_utf8_lossy();
    let stem = last.rsplit_once('.').map_or(&*last, |(stem, _)| stem);
    let stem = if (1..=60).contains(&stem.chars().count()) { stem } else { "picture" };
    format!("{stem}.{}", kind.trim_end_matches("+xml").replace("jpeg", "jpg"))
}

/// What kind of picture the app can show this is, as it stands after `image/`.
pub fn kind(picture: &[u8]) -> Option<&'static str> {
    match imagesize::image_type(picture) {
        Ok(ImageType::Jpeg) => Some("jpeg"),
        Ok(ImageType::Png) => Some("png"),
        Ok(ImageType::Gif) => Some("gif"),
        Ok(ImageType::Webp) => Some("webp"),
        _ => is_drawing(picture).then_some("svg+xml"),
    }
}

/// Whether this is an SVG, whatever is said before that begins.
pub fn is_drawing(file: &[u8]) -> bool {
    let mut rest = str::from_utf8(file).unwrap_or_default().trim_start_matches('\u{feff}').trim_start();
    while rest.starts_with("<?") || rest.starts_with("<!") {
        rest = rest.split_once('>').map_or("", |(_, rest)| rest.trim_start());
    }
    rest.starts_with("<svg")
}

/// What came from an address, or from where that led on to. `None` when there is
/// nothing.
pub struct Answer {
    pub from: Url,
    pub body: Option<Vec<u8>>,
}

/// Asks for a `page`, or for a picture that it names, which some hosts give only
/// to who has seen the page, and reads as much as `most` of it. `None` when
/// nobody answers.
pub async fn ask(client: &Client, url: &str, page: Option<&Url>, most: usize) -> Option<Answer> {
    // No name is looked up for a bare address, so nobody would have checked it.
    let url = Url::parse(url).ok().filter(|url| url.domain().is_some())?;
    let mut question = client.get(url);
    if let Some(page) = page {
        question = question.header(REFERER, page.as_str());
    }
    let mut answer = question.send().await.ok()?;
    let from = answer.url().clone();
    if !answer.status().is_success() {
        return Some(Answer { from, body: None });
    }
    let mut body = vec![];
    while body.len() < most
        && let Some(more) = answer.chunk().await.ok()?
    {
        body.extend(more);
    }
    Some(Answer { from, body: Some(body) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_written_out_in_its_address_becomes_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let picture = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x08\0\0\0\x08\x08\x06\0\0\0";
        let address = format!("data:image/jpeg;base64,{}", STANDARD.encode(picture));
        let file = fetch_picture(dir.path(), &address).unwrap();
        assert_eq!(file.name, "picture.png", "it is called what it is, and not what it is said to be");
        let store = Store::open(dir.path()).unwrap();
        assert_eq!(std::fs::read(store.file(&file.id).unwrap()).unwrap(), picture);
        assert_eq!(fetch_picture(dir.path(), &address).unwrap(), file);
        assert!(fetch_picture(dir.path(), "data:image/png;base64,PGh0bWw+").is_err(), "this is no picture");
    }

    #[test]
    fn a_picture_is_called_as_at_its_address() {
        for (address, called) in [
            ("https://shop.example/img/lamp.png?w=600", "lamp.png"),
            ("https://shop.example/%E5%8F%B0%E7%81%AF.jpg", "台灯.png"),
            ("https://shop.example/", "picture.png"),
            (&format!("https://cdn.example/{}", "x".repeat(80)), "picture.png"),
        ] {
            assert_eq!(name(address, "png"), called);
        }
    }
}
