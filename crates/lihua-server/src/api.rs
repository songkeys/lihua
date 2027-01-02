//! What a server can be asked. `lihua_sync::protocol` has the words for it.

use std::{
    cell::Cell,
    collections::BTreeMap,
    convert::Infallible,
    net::{IpAddr, Ipv6Addr, SocketAddr},
    sync::Arc,
    time::Duration,
};

use axum::{
    Json, Router,
    body::Bytes,
    extract::{ConnectInfo, DefaultBodyLimit, FromRequestParts, Path, Query, Request, State},
    http::{HeaderMap, StatusCode, request::Parts},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{delete, get, post},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use lihua_core::{
    Held, Store,
    notice::{self, Told},
    outside::is_public,
    store::{Actor, Answer as Carried, Command, Order, Page, Rows},
};
use lihua_sync::{
    HEAD, SignIn, Unsubscribed as Asked, portrait,
    protocol::{
        About, Added, AgentToken, Answers, Bell, Code, Enter, Entered, Got, Join, Knock, Letters, NewAgent, Orders,
        Ringer, Tokens, Unsubscribe, Unsubscribed, Wanted,
    },
};
use serde::Deserialize;
use tokio::{
    select,
    sync::watch,
    time::{Instant, sleep_until},
};
use tower_http::{
    compression::CompressionLayer, decompression::RequestDecompressionLayer, services::ServeFile, trace::TraceLayer,
};
use tracing::{Instrument, info_span};

use crate::{Caller, desk::away, failure::Failure, home::Home, house::House};

/// How many rows a page of the feed has.
const PAGE: usize = 500;
/// The longest a device can wait for an answer. Proxies on the way often give
/// up after thirty seconds.
const WAIT: u64 = 25;
/// The most that is read into memory of what a device sends.
const MESSAGE: usize = 10 << 20;
/// The same of a call for an iPhone, and of what that asks then.
const CALL: usize = 64 << 10;
/// The same for what it is told: letters that do not fit come the next time.
const ANSWER: usize = 4 << 20;
/// How long a phone waits for a face that is not known here yet. It shows nothing until then.
const PATIENCE: Duration = Duration::from_secs(3);

type Here = State<Arc<House>>;
type Answer<T> = Result<Json<T>, Failure>;
type Done = Result<StatusCode, Failure>;

/// Everything the server answers. `agents` is what is behind `/mcp`.
pub fn router(house: Arc<House>, agents: Router) -> Router {
    let words = Router::new()
        .route("/", get(async || "This is a Lihua server. Enter its address in the Lihua app.\n"))
        // Hands the link of a letter on to the app, and the one that lets another device in.
        .route("/open", get(open))
        .route("/link", get(open))
        // Where Microsoft sends administrators who were to approve Lihua.
        .route("/approved", get(async || Html([HEAD, include_str!("approved.html")].concat())))
        .route("/v1", get(about))
        .route("/v1/sign-in", post(sign_in))
        .route("/v1/pair", post(pair))
        .route("/v1/codes", post(code))
        .route("/v1/rows", post(take_rows).layer(RequestDecompressionLayer::new()))
        .route("/v1/changes", get(changes))
        .route("/v1/commands", post(commands))
        .route("/v1/letters", post(letters))
        .route("/v1/accounts", post(add_account))
        .route("/v1/unsubscribe", post(unsubscribe))
        .route("/v1/refresh", post(refresh))
        .route("/v1/tokens", get(tokens).post(let_agent_in))
        .route("/v1/tokens/{id}", delete(revoke))
        .route("/v1/bell", get(ringer).put(hang))
        .route("/v1/notices", post(notice).layer(DefaultBodyLimit::max(CALL)))
        .route("/v1/knocks", post(knock).layer(DefaultBodyLimit::max(CALL)))
        .route("/v1/person", delete(move_out))
        .layer(middleware::from_fn(to_the_end))
        .layer(CompressionLayer::new());
    let agents = agents.layer(middleware::from_fn_with_state(house.clone(), only_agents));
    // What stands in the query is nobody's business: names of files, say.
    let span = |request: &Request| info_span!("request", method = %request.method(), path = request.uri().path());
    words
        .route("/v1/files/{id}", get(file).put(take_part))
        .nest("/mcp", agents.with_state(()))
        .layer(DefaultBodyLimit::max(MESSAGE))
        // What went wrong is told where it did.
        .layer(TraceLayer::new_for_http().make_span_with(span).on_failure(()))
        .with_state(house)
}

async fn open() -> Html<String> {
    Html([HEAD, include_str!("open.html")].concat())
}

/// Carries out what was asked for, even if whoever asked hangs up meanwhile. Left
/// halfway, mail that was to be deleted would stay here, and a mailbox that is to
/// let nobody in any more would still do it.
async fn to_the_end(request: Request, next: Next) -> Result<Response, Failure> {
    let answer = tokio::spawn(next.run(request).in_current_span());
    answer.await.map_err(|panic| Failure::Ours(panic.to_string()))
}

/// A device that has shown its token.
struct Device {
    home: Arc<Home>,
    /// The id of its token.
    token: String,
}

impl FromRequestParts<Arc<House>> for Device {
    type Rejection = Failure;

    async fn from_request_parts(parts: &mut Parts, house: &Arc<House>) -> Result<Device, Failure> {
        let (bearer, home) = house.who(&parts.headers).await?;
        if bearer.agent { Err(Failure::NoToken) } else { Ok(Device { home, token: bearer.token }) }
    }
}

/// Somebody at the door, who has not been there too often.
struct Visitor;

impl FromRequestParts<Arc<House>> for Visitor {
    type Rejection = Failure;

    async fn from_request_parts(parts: &mut Parts, house: &Arc<House>) -> Result<Visitor, Failure> {
        let Ok(Origin(from)) = Origin::from_request_parts(parts, house).await;
        house.may_come(from)?;
        Ok(Visitor)
    }
}

/// Where a request comes from. Whoever has one of the long addresses has all that begin like it.
struct Origin(IpAddr);

impl FromRequestParts<Arc<House>> for Origin {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &Arc<House>) -> Result<Origin, Infallible> {
        let ConnectInfo(peer) = *parts.extensions.get::<ConnectInfo<SocketAddr>>().expect("whoever has connected");
        Ok(Origin(match origin(peer.ip(), &parts.headers).to_canonical() {
            IpAddr::V6(ip) => Ipv6Addr::from_bits(ip.to_bits() >> 64 << 64).into(),
            ip => ip,
        }))
    }
}

/// Where a request comes from. What stands in front of the server adds that at
/// the end of a header, after whatever the sender has written there.
fn origin(peer: IpAddr, headers: &HeaderMap) -> IpAddr {
    if is_public(peer) {
        return peer;
    }
    let lines = headers.get_all("x-forwarded-for").iter().filter_map(|line| line.to_str().ok());
    let mut hops = lines.flat_map(|line| line.split(',')).filter_map(|hop| hop.trim().parse().ok());
    hops.rfind(|hop| is_public(*hop)).unwrap_or(peer)
}

/// Lets agents through to their tools, and says which one it is.
async fn only_agents(State(house): Here, mut request: Request, next: Next) -> Result<Response, Failure> {
    let (bearer, home) = house.who(request.headers()).await?;
    if !bearer.agent {
        return Err(Failure::NoToken);
    }
    let caller = Caller { agent: bearer.name, dir: home.dir.clone(), machine: house.machine.clone() };
    request.extensions_mut().insert(caller);
    Ok(next.run(request).await)
}

async fn about(State(house): Here) -> Json<About> {
    Json(About { lihua: env!("CARGO_PKG_VERSION").into(), open: house.is_open() })
}

async fn sign_in(State(house): Here, _: Visitor, Json(enter): Json<Enter>) -> Answer<Entered> {
    Ok(Json(house.sign_in(enter).await?))
}

async fn pair(State(house): Here, _: Visitor, Json(Join { code, device }): Json<Join>) -> Answer<Entered> {
    Ok(Json(house.pair(code, device).await?))
}

async fn code(State(house): Here, Device { home, .. }: Device) -> Answer<Code> {
    Ok(Json(house.code(&home.id).await?))
}

/// What a device waits for, until it has waited long enough.
struct News {
    written: watch::Receiver<()>,
    closing: watch::Receiver<bool>,
    until: Instant,
}

impl News {
    /// Hears of all that is written from now on, for so many seconds.
    fn of(house: &House, home: &Home, wait: u64) -> News {
        let until = Instant::now() + Duration::from_secs(wait.min(WAIT));
        News { written: home.listen(), closing: house.closing.subscribe(), until }
    }

    /// Waits until something was written. False when it is time to answer.
    async fn come(&mut self) -> bool {
        select! {
            biased;
            _ = sleep_until(self.until) => false,
            _ = self.closing.wait_for(|closing| *closing) => false,
            _ = self.written.changed() => true,
        }
    }
}

/// Takes a part of the mail of somebody's computer, which moves here. Of all
/// that is here already the computer has only a copy.
async fn take_rows(Device { home, .. }: Device, Json(rows): Json<Rows>) -> Done {
    if home.is_looked_after() {
        return Err(Failure::LivesHere);
    }
    home.store.with(move |store| store.take_rows(&rows)).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Since {
    /// The `next` of the last page, or nothing for the first look.
    after: Option<String>,
    /// How many seconds to wait until there is something to tell.
    #[serde(default)]
    wait: u64,
}

async fn changes(
    State(house): Here,
    Device { home, .. }: Device,
    Query(Since { after, wait }): Query<Since>,
) -> Answer<Page> {
    if !home.is_looked_after() {
        // A computer asks this once it has handed over everything.
        house.settle(&home, &house.door.lock().await).await?;
    }
    let mut news = News::of(&house, &home, wait);
    loop {
        let after = after.clone();
        let page = home.store.with(move |store| store.page(after.as_deref(), PAGE)).await?;
        let page = page.ok_or(Failure::StartOver)?;
        if !page.changes.is_empty() || page.more || !news.come().await {
            return Ok(Json(page));
        }
    }
}

async fn commands(
    State(house): Here,
    Device { home, .. }: Device,
    Json(Orders { orders, zone }): Json<Orders>,
) -> Answer<Answers> {
    let on_accounts = |order: &Order| matches!(order.command["do"].as_str(), Some("updateAccount" | "removeAccount"));
    let door = if orders.iter().any(on_accounts) { Some(house.door.lock().await) } else { None };
    let person = home.id.clone();
    let taken = match &door {
        Some(_) => house.people.with(move |people| people.taken(&person)).await?,
        None => vec![],
    };
    let (orders, (answers, mut at)) = home
        .store
        .with(move |store| {
            if let Some(zone) = zone {
                store.set_zone(&zone)?;
            }
            let carried = store.carry(&orders, &taken)?;
            Ok((orders, carried))
        })
        .await?;
    if let Some(door) = door {
        at = house.identify(&home, &door).await?;
    }
    home.changed();
    for (order, answer) in orders.iter().zip(&answers) {
        if order.command["do"] == "forgetAgent" && matches!(answer, Carried::Done(_)) {
            let (person, name) = (home.id.clone(), order.command["name"].as_str().unwrap_or_default().to_owned());
            house.people.with(move |people| people.revoke_agent(&person, &name)).await?;
        }
    }
    Ok(Json(Answers { answers, at }))
}

async fn letters(
    State(house): Here,
    Device { home, .. }: Device,
    Json(Wanted { ids, whole, wait }): Json<Wanted>,
) -> Answer<Letters> {
    if whole {
        let (ids, machine) = (ids.clone(), house.machine.clone());
        let fetch = move |store: &mut Store| {
            let fetched = lihua_sync::download(store.dir(), &machine, &ids);
            // What has come is worth an answer without the rest.
            if !ids.iter().any(|id| store.message(id).is_ok_and(|message| message.held == Held::Whole)) {
                fetched?;
            }
            Ok(())
        };
        home.errand(fetch).await?;
    } else {
        let (wanted, mut news) = (ids.clone(), News::of(&house, &home, wait));
        let mut lacking = home.store.with(move |store| store.wait_for_words(&wanted)).await?;
        if !lacking.is_empty() {
            // The engine fetches them.
            home.changed();
        }
        while !lacking.is_empty() && news.come().await {
            let lack = move |store: &mut Store| {
                let still = lacking.into_iter().map(|id| Ok(store.is_without_words(&id)?.then_some(id)));
                still.filter_map(Result::transpose).collect()
            };
            lacking = home.store.with(lack).await?;
        }
    }
    let read = move |store: &mut Store| {
        let (mut letters, mut coming, mut size) = (BTreeMap::new(), vec![], 0);
        let mut ids = ids.into_iter();
        while size < ANSWER
            && let Some(id) = ids.next()
        {
            if let Some(words) = store.words(&id)? {
                size += words.text.len() + words.history.len() + words.html.as_ref().map_or(0, String::len);
                letters.insert(id, words);
            } else if store.is_without_words(&id)? {
                coming.push(id);
            }
        }
        let files = store.tell_files(&letters.keys().collect::<Vec<_>>())?;
        Ok(Letters { letters, files, later: ids.collect(), coming })
    };
    Ok(Json(home.store.with(read).await?))
}

async fn file(
    State(house): Here,
    Device { home, .. }: Device,
    Path(id): Path<String>,
    request: Request,
) -> Result<Response, Failure> {
    let (wanted, machine) = (id.clone(), house.machine.clone());
    let here = home.store.with(move |store| Ok(store.file(&wanted).ok())).await?;
    let path = match here {
        Some(path) => path,
        None => home.errand(move |store| Ok(lihua_sync::file(store.dir(), &machine, &id)?)).await?,
    };
    Ok(ServeFile::new(path).try_call(request).await?.into_response())
}

#[derive(Deserialize)]
struct Part {
    /// What the file is called.
    name: String,
    /// How much of it the device takes to be here, and how much there is, in
    /// bytes.
    from: u64,
    size: u64,
}

/// Takes a part of a file that goes out with a draft, before the draft itself
/// comes.
async fn take_part(
    Device { home, .. }: Device,
    Path(id): Path<String>,
    Query(Part { name, from, size }): Query<Part>,
    content: Bytes,
) -> Answer<Got> {
    let bytes = home.store.with(move |store| store.take_part(&id, &name, from, size, &content)).await?;
    Ok(Json(Got { bytes }))
}

/// Adds a mailbox, or signs in to one again.
async fn add_account(
    State(house): Here,
    Device { home, .. }: Device,
    _: Visitor,
    Json(new): Json<SignIn>,
) -> Answer<Added> {
    house.may_try(&new.server)?;
    let new = house.check(new).await?;
    let door = house.door.lock().await;
    let id = house.keep(&home, new, &door).await?;
    let at = house.identify(&home, &door).await?;
    Ok(Json(Added { id, at }))
}

async fn unsubscribe(
    State(house): Here,
    Device { home, .. }: Device,
    Json(Unsubscribe { message, agent, reason }): Json<Unsubscribe>,
) -> Answer<Unsubscribed> {
    let machine = house.machine.clone();
    let ask = move |store: &mut Store| {
        let message = store.message(&message)?;
        let actor = agent.map_or(Actor::User, Actor::Agent);
        let by_hand = match lihua_sync::unsubscribe(store, &machine, &actor, &message, reason.as_deref())? {
            Asked::Done => None,
            Asked::Page(url) | Asked::Mail(url) => Some(url),
        };
        Ok(Unsubscribed { by_hand, at: store.last_change()? })
    };
    Ok(Json(home.errand(ask).await?))
}

async fn refresh(Device { home, .. }: Device) -> StatusCode {
    home.refresh();
    StatusCode::NO_CONTENT
}

async fn tokens(State(house): Here, Device { home, token }: Device) -> Answer<Tokens> {
    let person = home.id.clone();
    Ok(Json(Tokens { tokens: house.people.with(move |people| people.tokens(&person, &token)).await? }))
}

async fn let_agent_in(
    State(house): Here,
    Device { home, .. }: Device,
    Json(NewAgent { name, level }): Json<NewAgent>,
) -> Answer<AgentToken> {
    let (person, name) = (home.id.clone(), name.trim().to_lowercase());
    if name.is_empty() {
        return Err(Failure::Refused("the agent needs a name".into()));
    }
    // It can come the moment that it has the token.
    let may = Command::AgentLevel { name: name.clone(), level };
    let at =
        home.store.with(move |store| store.order::<()>(&Actor::User, may).and_then(|()| store.last_change())).await?;
    home.changed();
    let (id, token) = house.people.with(move |people| people.new_token(&person, true, &name)).await?;
    Ok(Json(AgentToken { id, token, at }))
}

/// Takes a token away: one of a device or an agent, or `this` that asks.
async fn revoke(State(house): Here, Device { home, token }: Device, Path(id): Path<String>) -> Done {
    let (person, id) = (home.id.clone(), if id == "this" { token } else { id });
    house.people.with(move |people| people.revoke(&person, &id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn ringer(State(house): Here, Device { token, .. }: Device) -> Answer<Ringer> {
    let hangs = house.people.with(move |people| people.has_bell(&token)).await?;
    Ok(Json(Ringer { key: house.ringer.key(), hangs }))
}

/// Calls the device that asks by this bell from now on.
async fn hang(State(house): Here, Device { token, .. }: Device, Json(bell): Json<Bell>) -> Done {
    if !house.ringer.reaches(&bell) {
        return Err(Failure::Refused("this leads to no push service".into()));
    }
    house.people.with(move |people| people.hang(&token, &bell)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Says to an iPhone what it was called for.
async fn notice(Device { home, .. }: Device, Json(asked): Json<notice::Asked>) -> Answer<Told> {
    let dir = home.dir.clone();
    // The others get at the store while a face is looked for.
    let told = away(move || {
        let (store, when) = (Store::open(dir)?, Cell::new(None));
        // How the phone writes that is known there only.
        let time = |span| {
            when.set(Some(span));
            "%{time}".to_owned()
        };
        let notice = store.notice(&asked.id, &asked.phrases, time)?;
        let change = store.last_change()?;
        let face = notice.sender.as_ref().and_then(|sender| portrait(&store, sender, false, PATIENCE).ok()?);
        let mut over = asked.lying;
        over.push(asked.id);
        over.retain(|id| matches!(store.still_waits(id), Ok(false)));
        let (when, face) = (when.get(), face.map(|face| STANDARD.encode(face)));
        Ok(Told { notice, change, when, face, over, unread: store.unread()? })
    });
    told.await.map(Json)
}

/// Calls an iPhone for a server that Apple does not take calls from.
async fn knock(State(house): Here, Origin(from): Origin, Json(knock): Json<Knock>) -> Done {
    house.may_knock(from)?;
    match house.ringer.pass_on(&knock).await {
        Some(Ok(there)) => Ok(if there { StatusCode::NO_CONTENT } else { StatusCode::GONE }),
        Some(Err(why)) => Err(Failure::Ours(format!("an iPhone could not be called: {why}"))),
        None => Err(Failure::Refused("this server makes no such calls".into())),
    }
}

async fn move_out(State(house): Here, Device { home, .. }: Device) -> Done {
    house.move_out(&home).await?;
    Ok(StatusCode::NO_CONTENT)
}
