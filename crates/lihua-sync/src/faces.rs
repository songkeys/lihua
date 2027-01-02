//! What those look like who write: the picture of a person, for their stamp, and
//! the logo of a company. A company is asked itself, at its domain and its site.
//! For a person it is the service their address is from, and Gravatar, where
//! people put a picture for all to see. That one learns whom the user writes
//! with, so it has a switch of its own.

use std::{
    cell::Cell,
    cmp::Reverse,
    fs,
    io::{Cursor, Write as _},
    path::{Path, PathBuf},
    time::Duration,
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ico::IconDir;
use imagesize::ImageSize;
use lihua_core::{Store, ids, page};
use reqwest::Url;
use serde::Serialize;
use sha2::{Digest, Sha256};
use simple_dns::{TYPE, rdata::RData};
use tokio::time::timeout;

use crate::{
    block_on, dns,
    net::{self, Error, Result},
    pictures::{Answer, PHONE, ask, is_drawing, kind},
    providers,
};

/// How long it counts what was found, or that nothing was.
const COUNTS: Duration = Duration::from_secs(30 * 24 * 3600);
/// How long it may take to look in all places.
const PATIENCE: Duration = Duration::from_secs(30);
/// How many of the pictures are tried that a page names.
const TRIED: usize = 4;
/// The most that is read of a page or a picture, in bytes.
const LARGEST: usize = 1 << 20;
/// The least that a picture has on each side, in pixels.
const SMALLEST: usize = 48;
/// What the largest stamp and mark take, and what sites make for a home screen.
const ENOUGH: usize = 180;

/// What is known of somebody's looks.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Face {
    /// Their picture, as a `data:` address.
    pub picture: Option<String>,
    /// Whether [`find_face`] may know more.
    pub due: bool,
}

/// What is here of the looks of whoever writes from an address: a person's
/// picture, or the logo of the `company`. No address stands for the user. This
/// asks nobody.
pub fn face(store: &Store, address: &str, company: bool) -> lihua_core::Result<Face> {
    let sender = Sender::new(store, address, company)?;
    if let Ok(chosen) = fs::read(&sender.chosen) {
        return Ok(Face { picture: shown(&chosen), due: false });
    }
    let settings = store.settings()?;
    if !settings.remote_images || !(address.is_empty() || store.deals_with(address)?) {
        return Ok(Face::default());
    }
    let since = fs::metadata(&sender.found).and_then(|found| found.modified()).ok().and_then(|at| at.elapsed().ok());
    let due = since.is_none_or(|age| age > COUNTS) && !sender.sources(settings.gravatar).is_empty();
    Ok(Face { picture: fs::read(&sender.found).ok().and_then(|found| shown(&found)), due })
}

/// Looks for it where it may be, and keeps what comes of that. When nobody
/// answers, nothing does.
pub fn find_face(dir: impl Into<PathBuf>, address: &str, company: bool) -> Result<Option<String>> {
    let store = Store::open(dir)?;
    let known = face(&store, address, company)?;
    if known.due { look_for(&store, address, company, PATIENCE) } else { Ok(known.picture) }
}

/// Does that, for no longer than this.
pub fn look_for(store: &Store, address: &str, company: bool, patience: Duration) -> Result<Option<String>> {
    let sender = Sender::new(store, address, company)?;
    // Many sites say only to a phone what they want to look like on its home screen.
    let client =
        net::outside()?.user_agent(PHONE).build().map_err(|e| Error::Insecure(address.into(), e.to_string()))?;
    let answered = Cell::new(false);
    let looking = look(sender.sources(store.settings()?.gravatar), async |url, page| {
        let answer = ask(&client, url, page, LARGEST).await?;
        answered.set(true);
        Some(answer)
    });
    match block_on(async { timeout(patience, looking).await }) {
        Ok(found) if answered.get() => {
            let found = found.unwrap_or_default();
            keep(store, &sender.found, &found)?;
            Ok(shown(&found))
        }
        _ => Err(Error::Offline),
    }
}

/// Has a person shown by the picture that the user has for them, or by none.
pub fn choose_face(store: &Store, address: &str, picture: Option<&[u8]>) -> lihua_core::Result<()> {
    keep(store, &Sender::new(store, address, false)?.chosen, picture.unwrap_or_default())
}

struct Sender {
    /// Where they may be known. That is one address, unless it is the user.
    addresses: Vec<String>,
    /// The domain of a company as it is registered, without what stands before
    /// it for its mail.
    company: Option<String>,
    /// Where the picture is that was found. An empty file says there is none.
    found: PathBuf,
    /// The same as the user wants it for this address, whatever is found of a
    /// person or a company.
    chosen: PathBuf,
}

/// Where a picture may be.
#[derive(Debug, PartialEq)]
enum Source {
    /// A domain, that names a logo to stand beside its mail (BIMI).
    Domain(String),
    /// A host, whose page names what it has for the home screen of a phone.
    Site(String),
    /// The address of the picture itself, if there is one.
    Here(String),
}

impl Sender {
    fn new(store: &Store, address: &str, company: bool) -> lihua_core::Result<Sender> {
        let address = address.trim().to_lowercase();
        let domain = address.rsplit_once('@').and_then(|(_, domain)| psl::domain_str(domain)).unwrap_or_default();
        let company = company.then(|| domain.to_owned());
        let faces = store.dir().join("faces");
        let own = address.is_empty();
        let addresses = if own { own_addresses(store)? } else { vec![address] };
        let person = faces.join(ids::derived("per", &addresses.iter().map(String::as_str).collect::<Vec<_>>()));
        // What the user looks like does not change with the addresses they have.
        let chosen = if own { faces.join("own.chosen") } else { person.with_extension("chosen") };
        let found = company.as_ref().map_or(person, |domain| faces.join(ids::derived("com", &[domain])));
        Ok(Sender { addresses, company, found, chosen })
    }

    /// Who may be asked for it, the best first.
    fn sources(&self, gravatar: bool) -> Vec<Source> {
        if let Some(domain) = &self.company {
            // Anybody may write from the domain of a mail service. And where anybody may have a domain, one that is
            // only for this letter would tell its sender that somebody has got it.
            let shared = psl::suffix(domain.as_bytes()).is_some_and(|suffix| suffix.typ() == Some(psl::Type::Private));
            let service = self.addresses.iter().any(|address| providers::for_email(address).is_some());
            if domain.is_empty() || shared || service {
                return vec![];
            }
            let sites = [format!("www.{domain}"), domain.clone()].map(Source::Site);
            return [Source::Domain(domain.clone())].into_iter().chain(sites).collect();
        }
        let mut sources = vec![];
        for address in &self.addresses {
            let number = address.strip_suffix("@qq.com").filter(|name| name.bytes().all(|b| b.is_ascii_digit()));
            if let Some(number) = number {
                // Of whoever has no picture there comes one of 40 by 40 pixels.
                sources.push(Source::Here(format!("https://q1.qlogo.cn/g?b=qq&nk={number}&s=140")));
            }
            if gravatar {
                let hash: String = Sha256::digest(address).iter().map(|byte| format!("{byte:02x}")).collect();
                sources.push(Source::Here(format!("https://gravatar.com/avatar/{hash}?s={ENOUGH}&d=404")));
            }
        }
        sources
    }
}

/// Where the user is known, first of all by what they sign in with. The
/// addresses of the sample are nobody's.
fn own_addresses(store: &Store) -> lihua_core::Result<Vec<String>> {
    let accounts = store.accounts()?;
    let real = accounts.iter().filter(|account| account.server.is_some());
    Ok(real.flat_map(|account| account.addresses().cloned()).collect())
}

/// Whole or not at all, since somebody may read it meanwhile.
fn keep(store: &Store, path: &Path, picture: &[u8]) -> lihua_core::Result<()> {
    fs::create_dir_all(store.dir().join("faces"))?;
    let mut file = store.blank_file()?;
    file.write_all(picture)?;
    file.persist(path).map_err(|failed| failed.error)?;
    Ok(())
}

/// A picture as the app can show it, if this is one.
fn shown(picture: &[u8]) -> Option<String> {
    Some(format!("data:image/{};base64,{}", kind(picture)?, STANDARD.encode(picture)))
}

/// The largest picture in an icon as Windows has them, as a PNG. Whatever is no
/// such icon stays as it is.
fn unpacked(picture: Vec<u8>) -> Vec<u8> {
    let largest = || {
        let icon = IconDir::read(Cursor::new(&picture)).ok()?;
        let largest = icon.entries().iter().max_by_key(|entry| (entry.width(), entry.bits_per_pixel()))?;
        let mut png = vec![];
        largest.decode().ok()?.write_png(&mut png).ok()?;
        Some(png)
    };
    largest().unwrap_or(picture)
}

/// Whether this is a whole picture, and shows something at the size of a stamp.
fn will_do(picture: &[u8]) -> bool {
    let large = |size: ImageSize| size.width.min(size.height) >= SMALLEST;
    picture.len() < LARGEST && imagesize::blob_size(picture).map_or_else(|_| is_drawing(picture), large)
}

/// The first picture that one of these has.
async fn look(sources: Vec<Source>, ask: impl AsyncFn(&str, Option<&Url>) -> Option<Answer>) -> Option<Vec<u8>> {
    for source in sources {
        let (pictures, page) = match source {
            Source::Domain(domain) => (named_by(&domain).await.into_iter().collect(), None),
            Source::Site(host) => match ask(&format!("https://{host}/"), None).await {
                Some(front) => (on_page(&front), Some(front.from)),
                None => continue,
            },
            Source::Here(picture) => (vec![picture], None),
        };
        for picture in pictures {
            let picture = ask(&picture, page.as_ref()).await.and_then(|answer| answer.body).map(unpacked);
            if let Some(picture) = picture.filter(|picture| will_do(picture)) {
                return Some(picture);
            }
        }
    }
    None
}

/// Where a domain has its logo for apps that show mail.
async fn named_by(domain: &str) -> Option<String> {
    let records = dns::records(&format!("default._bimi.{domain}"), TYPE::TXT).await.ok()?;
    records.into_iter().find_map(|record| match record {
        RData::TXT(text) => logo_in(&String::try_from(text).ok()?),
        _ => None,
    })
}

fn logo_in(record: &str) -> Option<String> {
    let mut parts = record.strip_prefix("v=BIMI1")?.split(';').map(str::trim);
    parts.find_map(|part| part.strip_prefix("l=")).filter(|logo| !logo.is_empty()).map(str::to_owned)
}

/// The pictures that stand for the site of a page, the best first. Those for a
/// home screen fill their square, and the others may be anything. How large one
/// is that does not say so shows once it is here.
fn on_page(front: &Answer) -> Vec<String> {
    let page = String::from_utf8_lossy(front.body.as_deref().unwrap_or_default());
    // It names them at the top, and may go on for megabytes.
    let page = page::read(page.split("<body").next().unwrap_or_default()).unwrap_or_default();
    let mut icons = vec![];
    for link in page.select("link[rel][href]:not([media*=dark])").iter() {
        let said = |name: &str| link.attr(name).unwrap_or_default().to_lowercase();
        let (rel, sizes) = (said("rel"), said("sizes"));
        let home = rel.starts_with("apple-touch-icon");
        let size = sizes.split(|c: char| !c.is_ascii_digit()).filter_map(|side| side.parse::<usize>().ok()).max();
        let drawn = said("type").contains("svg") || said("href").ends_with(".svg");
        let worth = size.unwrap_or(if home || drawn { ENOUGH } else { SMALLEST });
        if (home || rel.split_whitespace().any(|rel| rel == "icon"))
            && worth >= SMALLEST
            && let Ok(url) = front.from.join(&link.attr("href").unwrap_or_default())
        {
            icons.push(((home, worth.min(ENOUGH)), url));
        }
    }
    icons.sort_by_key(|(worth, _)| Reverse(*worth));
    // Some name the same one for every size.
    icons.dedup_by(|one, other| one.1 == other.1);
    icons.truncate(TRIED);
    // Where a phone and a browser look that were not told.
    let usual = ["/apple-touch-icon.png", "/favicon.ico"].into_iter().flat_map(|path| front.from.join(path));
    icons.into_iter().map(|(_, url)| url).chain(usual).map(String::from).collect()
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use ico::{IconDirEntry, IconImage, ResourceType};
    use lihua_core::{
        Held, Role, Server, mime,
        store::{Actor, Command, Letter},
    };
    use serde_json::{Map, json};

    use super::*;

    /// As much of a PNG as says how large it is.
    fn png(side: u32) -> Vec<u8> {
        let side = side.to_be_bytes();
        [b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".as_slice(), &side, &side, &[8, 6, 0, 0, 0]].concat()
    }

    #[test]
    fn a_page_names_first_what_it_has_for_a_home_screen() {
        let page = r#"
            <link rel="shortcut icon" href="mark.ico"><link rel="icon" sizes="32x32" href="32.png">
            <link rel="icon" type="image/svg+xml" href="mark.svg">
            <link rel="icon" type="image/svg+xml" href="night.svg" media="(prefers-color-scheme: dark)">
            <link rel="apple-touch-icon" sizes="120x120" href="120.png">
            <link rel="apple-touch-icon" sizes="180x180" href="//cdn.shop.example/icon.png">
            <link rel="apple-touch-icon" href="//cdn.shop.example/icon.png">"#;
        let front = Answer { from: Url::parse("https://m.shop.example/en/").unwrap(), body: Some(page.into()) };
        let icons = [
            "https://cdn.shop.example/icon.png",
            "https://m.shop.example/en/120.png",
            "https://m.shop.example/en/mark.svg",
            "https://m.shop.example/en/mark.ico",
            "https://m.shop.example/apple-touch-icon.png",
            "https://m.shop.example/favicon.ico",
        ];
        assert_eq!(on_page(&front), icons);
        let endless = Answer { body: Some(format!("{page}<body>{}", "<div>".repeat(LARGEST / 5)).into()), ..front };
        assert_eq!(on_page(&endless), icons);
    }

    #[test]
    fn a_domain_names_its_logo() {
        let logo = "https://shop.example/logo.svg";
        assert_eq!(logo_in(&format!("v=BIMI1; l={logo}; a=;")).as_deref(), Some(logo));
        assert_eq!(logo_in("v=BIMI1; l=; a=;"), None);
        assert_eq!(logo_in("v=spf1 -all"), None);
    }

    #[test]
    fn it_looks_on_until_there_is_a_picture_that_will_do() {
        let web = [
            ("https://shop.example/", b"<title>Shop</title>".to_vec()),
            ("https://shop.example/apple-touch-icon.png", png(180)),
            ("https://faces.example/nobody", png(40)),
            ("https://faces.example/cut-off", [png(180), vec![0; LARGEST]].concat()),
            ("https://faces.example/words", b"<html>Not found</html>".to_vec()),
        ];
        let look = |sources: Vec<Source>| {
            block_on(look(sources, async |url, _| {
                let (at, body) = web.iter().find(|(at, _)| *at == url)?;
                Some(Answer { from: Url::parse(at).unwrap(), body: Some(body.clone()) })
            }))
        };
        // There is no host with www here.
        let sites = || ["www.shop.example", "shop.example"].map(|host| Source::Site(host.into()));
        assert_eq!(look(sites().into()), Some(png(180)));
        let faces = || ["nobody", "cut-off", "words"].map(|it| Source::Here(format!("https://faces.example/{it}")));
        assert_eq!(look(faces().into()), None);
        assert_eq!(look(faces().into_iter().chain(sites()).collect()), Some(png(180)));
    }

    #[test]
    fn the_largest_picture_is_taken_out_of_an_icon() {
        let mut icon = IconDir::new(ResourceType::Icon);
        for side in [16, 48, 32] {
            let picture = IconImage::from_rgba_data(side, side, vec![0; (4 * side * side) as usize]);
            icon.add_entry(IconDirEntry::encode_as_bmp(&picture).unwrap());
        }
        let mut file = vec![];
        icon.write(&mut file).unwrap();
        let picture = unpacked(file);
        assert!(shown(&picture).unwrap().starts_with("data:image/png"));
        assert_eq!(imagesize::blob_size(&picture).unwrap(), ImageSize { width: 48, height: 48 });
        assert_eq!(unpacked(png(180)), png(180));
    }

    #[test]
    #[ignore = "asks a few well-known companies"]
    fn companies_have_their_logos_where_it_looks() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        for address in ["noreply@github.com", "news@email.apple.com", "notice@douban.com", "hello@stripe.com"] {
            let client = net::outside().unwrap().user_agent(PHONE).build().unwrap();
            let sources = Sender::new(&store, address, true).unwrap().sources(false);
            assert!(
                block_on(look(sources, async |url, page| ask(&client, url, page, LARGEST).await)).is_some(),
                "{address}"
            );
        }
    }

    #[test]
    fn it_asks_only_where_there_may_be_one() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let sources =
            |address: &str, company, gravatar| Sender::new(&store, address, company).unwrap().sources(gravatar);
        let shop = [
            Source::Domain("shop.co.uk".into()),
            Source::Site("www.shop.co.uk".into()),
            Source::Site("shop.co.uk".into()),
        ];
        assert_eq!(sources("News@mail.shop.co.uk", true, true), shop);
        assert_eq!(sources("news@gmail.com", true, true), []);
        assert_eq!(sources("news@mail.letter1.workers.dev", true, true), []);

        let picture = Source::Here("https://q1.qlogo.cn/g?b=qq&nk=10000&s=140".into());
        assert_eq!(sources("10000@qq.com", false, false), [picture]);
        // What Gravatar gives as an example.
        let who = "MyEmailAddress@example.com ";
        let hash = "84059b07d4be67b806386c0aad8070a23f18836bbaae342275dc0a83414c32ee";
        let picture = Source::Here(format!("https://gravatar.com/avatar/{hash}?s=180&d=404"));
        assert_eq!(sources(who, false, true), [picture]);
        assert_eq!(sources(who, false, false), []);
    }

    #[test]
    fn what_the_user_chose_counts_more_than_what_is_found() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path()).unwrap();
        let server = providers::for_email("hua@icloud.com").unwrap().hosts.map(Server::Hosts);
        let account = store.add_account("hua@icloud.com", "Li Hua", "Letters", server).unwrap().id;
        let who = "10000@qq.com";
        let hello = format!("From: {who}\r\nMessage-ID: <1@qq.com>\r\n\r\nHello");
        let hello = mime::read(hello.as_bytes(), lihua_core::now(), Held::Whole).unwrap();
        store.arrive(&account, &Letter { old: true, ..Letter::new(Role::Inbox, &hello) }).unwrap();
        let unknown = |due| Face { picture: None, due };
        for leave in [false, true] {
            let change = Map::from_iter([("remoteImages".to_owned(), json!(leave))]);
            store.order::<()>(&Actor::User, Command::SetSettings { change }).unwrap();
            assert_eq!(face(&store, who, false).unwrap(), unknown(leave), "it takes the user's leave");
        }
        let found = Sender::new(&store, who, false).unwrap().found;
        keep(&store, &found, &png(140)).unwrap();
        let known = |due| Face { picture: shown(&png(140)), due };
        assert_eq!(face(&store, who, false).unwrap(), known(false));
        let file = fs::File::options().write(true).open(&found).unwrap();
        file.set_modified(SystemTime::now() - 2 * COUNTS).unwrap();
        assert_eq!(face(&store, who, false).unwrap(), known(true));

        for (choice, picture) in [(None, None), (Some(png(320)), shown(&png(320)))] {
            choose_face(&store, who, choice.as_deref()).unwrap();
            for company in [false, true] {
                let picture = picture.clone();
                assert_eq!(face(&store, who, company).unwrap(), Face { picture, due: false });
            }
        }
    }

    #[test]
    fn the_users_own_may_be_at_any_of_their_addresses() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path()).unwrap();
        let own = |store: &Store| Sender::new(store, "", false).unwrap();
        assert_eq!(own(&store).sources(true), []);

        let server = providers::for_email("hua@icloud.com").unwrap().hosts.map(Server::Hosts);
        let id = store.add_account("hua@icloud.com", "Li Hua", "Letters", server).unwrap().id;
        let also = |store: &mut Store, aliases: &[&str]| {
            let change = Map::from_iter([("aliases".to_owned(), json!(aliases))]);
            store.order::<()>(&Actor::User, Command::UpdateAccount { id: id.clone(), change }).unwrap();
        };
        also(&mut store, &["10000@qq.com"]);
        assert_eq!(own(&store).sources(true).len(), 3);
        assert_eq!(own(&store).sources(false).len(), 1);
        assert_eq!(face(&store, "", false).unwrap(), Face { picture: None, due: true });
        assert_eq!(face(&store, "", true).unwrap(), Face::default(), "the user has no logo");

        choose_face(&store, "", Some(&png(320))).unwrap();
        also(&mut store, &[]);
        assert_eq!(face(&store, "", false).unwrap().picture, shown(&png(320)));
    }
}
