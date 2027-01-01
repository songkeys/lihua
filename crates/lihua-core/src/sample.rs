//! A mailbox to look around in: Li Hua, years after school, still writing to
//! the pen pals from the exam. Everyone in it is invented, and every address
//! ends in `.example`, which reaches nobody.
//!
//! It speaks the user's language. In the Chinese one only the pen pals write in
//! English, as they always have.
//!
//! The letters go in the way real mail does, as raw messages through
//! [`mime::read`] and [`Store::arrive`].

use std::path::PathBuf;

use jiff::{Timestamp, tz::TimeZone};
use mail_builder::{MessageBuilder, headers::raw::Raw};
use rusqlite::params;
use serde_json::json;

use crate::{
    Answer, Draft, DraftKind, Error, Every, Guest, Held, Meeting, Message, Method, Person, Repeats, Result, Role,
    Store, compose, meeting, mime,
    store::{self, Actor, Change, Command, Filter, Flags, Outcome, Part, Reading, View, Write, data_dir},
    when,
};

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

const HOME: &str = "lihua@letters.example";
const WORK: &str = "hua@northlane.example";
const SIDE: &str = "lihua@paperboat.example";

// Drawn as SVG, and made into these with `rsvg-convert cat.svg -o cat.png`
// and `rsvg-convert -f pdf signs.svg -o signs.pdf`.
const CAT: &[u8] = include_bytes!("../sample/cat.png");
const SIGNS: &[u8] = include_bytes!("../sample/signs.png");
const SIGNS_PDF: &[u8] = include_bytes!("../sample/signs.pdf");
const LETTERS: &[u8] = include_bytes!("../sample/letters.png");
const TRAIN: &[u8] = include_bytes!("../sample/train.png");
const BREAD: &[u8] = include_bytes!("../sample/bread.png");
const DESK: &[u8] = include_bytes!("../sample/desk.png");
const SHEETS: &[u8] = include_bytes!("../sample/sheets.png");
const ENVELOPES: &[u8] = include_bytes!("../sample/envelopes.png");
const INK: &[u8] = include_bytes!("../sample/ink.png");
const BOARDS: &[u8] = include_bytes!("../sample/boards.pdf");
const BLUE: &[u8] = include_bytes!("../sample/blue.png");
const PIER: &[u8] = include_bytes!("../sample/pier.png");
const INVOICE: &[u8] = include_bytes!("../sample/invoice.pdf");
const ORDER: &[u8] = include_bytes!("../sample/order.pdf");

/// Where the sample is, made if it is not there or cannot be read: another
/// version of Lihua may have made it. `greeting` is the letter that the app
/// greets with, its subject and its text. Whoever looks around has read it.
pub fn open(zh: bool, greeting: Option<(&str, &str)>) -> Result<PathBuf> {
    let dir = data_dir()?.join("sample");
    let mut store = Store::open(&dir).or_else(|_| {
        std::fs::remove_dir_all(&dir)?;
        Store::open(&dir)
    })?;
    if store.accounts()?.is_empty() {
        // Whoever pressed the button waits for all of it, and a slow disk takes its time over each letter.
        store.without_haste()?;
        fill(&mut store, zh, greeting)?;
    }
    Ok(dir)
}

/// Fills an empty store with the sample mailbox, in Chinese for `zh` and
/// otherwise in English.
pub fn fill(store: &mut Store, zh: bool, greeting: Option<(&str, &str)>) -> Result<()> {
    if !store.accounts()?.is_empty() {
        return Err(Error::Refused("this mailbox is not empty".into()));
    }
    for (email, label) in [
        (HOME, if zh { "个人" } else { "Personal" }),
        (WORK, if zh { "工作" } else { "Work" }),
        (SIDE, if zh { "开源" } else { "Side project" }),
    ] {
        store.add_account(email, if zh { "李华" } else { "Li Hua" }, label, None)?;
    }
    let signature = if zh {
        "**李华**\n\n北巷设计，导视与标识"
    } else {
        "**Li Hua**\n\nNorthlane, wayfinding and signs"
    };
    store.sign_with(None, signature, false, vec![])?;
    store.db.execute("UPDATE accounts SET signature = '' WHERE email <> ?", [WORK])?;
    for (email, folders, labels) in [
        (HOME, if zh { ["票据", "笔友", "出行"] } else { ["Pen pals", "Receipts", "Travel"] }, true),
        (WORK, if zh { ["海港博物馆", "票据", "出行"] } else { ["Harbour Museum", "Receipts", "Travel"] }, false),
    ] {
        store.db.execute(
            "UPDATE accounts SET folders = ?2, labels = ?3 WHERE email = ?1",
            params![email, json!(folders).to_string(), labels],
        )?;
    }
    let mut sample = Sample { store, now: crate::now(), zh };
    if let Some((subject, body)) = greeting {
        let from = (sample.me(HOME).0, "desk@lihua.example");
        sample.put(Letter {
            read: true,
            done: true,
            ..Letter::new("hello", from, sample.me(HOME), subject, 0, body)
        })?;
    }
    sample.done()?;
    sample.people()?;
    sample.invitations()?;
    sample.machines()?;
    sample.strangers()?;
    sample.agents()
}

struct Sample<'a> {
    store: &'a mut Store,
    now: i64,
    zh: bool,
}

/// One message, on its way into the sample.
struct Letter<'a> {
    id: &'a str,
    from: Name<'a>,
    to: Vec<Name<'a>>,
    subject: &'a str,
    ago: i64,
    /// Markdown, or HTML when it starts with a tag.
    body: &'a str,
    re: &'a [&'a str],
    pictures: &'a [(&'a str, &'a [u8])],
    files: &'a [(&'a str, &'a [u8])],
    /// The address to unsubscribe at, for lists.
    list: Option<&'a str>,
    /// Where an answer goes, if not to whom it is from.
    reply_to: Option<&'a str>,
    /// The user's address it came to where it does not say so, as a blind copy.
    blind: Option<&'a str>,
    /// From someone who never wrote before.
    stranger: bool,
    read: bool,
    done: bool,
}

impl<'a> Letter<'a> {
    fn new(id: &'a str, from: Name<'a>, to: Name<'a>, subject: &'a str, ago: i64, body: &'a str) -> Letter<'a> {
        Letter {
            id,
            from,
            to: vec![to],
            subject,
            ago,
            body,
            re: &[],
            pictures: &[],
            files: &[],
            list: None,
            reply_to: None,
            blind: None,
            stranger: false,
            read: false,
            done: false,
        }
    }
}

/// What somebody is called, and their address.
type Name<'a> = (&'a str, &'a str);

/// The same person in the Chinese mailbox and in the English one.
struct Friend {
    zh: Name<'static>,
    en: Name<'static>,
}

const fn pen_pal(name: &'static str, address: &'static str) -> Friend {
    Friend { zh: (name, address), en: (name, address) }
}

const TOM: Friend = pen_pal("Tom Whitfield", "tom@whitfield.example");
const LESLIE: Friend = pen_pal("Leslie Grant", "leslie@grant.example");
const PETER: Friend = pen_pal("Peter Novak", "peter@novak.example");
const AMY: Friend = pen_pal("Amy Clarke", "amy@clarke.example");
const MEI: Friend = Friend { zh: ("林梅", "mei@northlane.example"), en: ("Mei Lin", "mei@northlane.example") };
const YANG: Friend = Friend { zh: ("周扬", "zhouyang@hutong.example"), en: ("Zhou Yang", "zhouyang@hutong.example") };
const AUNT: Friend = Friend { zh: ("小姨", "xiaoyi@family.example"), en: ("Auntie", "xiaoyi@family.example") };
const CHEN: Friend = Friend { zh: ("陈师傅", "chen@fangdong.example"), en: ("Mr Chen", "chen@fangdong.example") };
const PRINTER: Friend =
    Friend { zh: ("韩立新", "han@haidi-print.example"), en: ("Jonas Weber", "jonas@weber-druck.example") };
const HOST: Friend =
    Friend { zh: ("沈若澜", "shen@signsandplaces.example"), en: ("Amara Okafor", "amara@signsandplaces.example") };

impl Sample<'_> {
    fn put(&mut self, letter: Letter) -> Result<String> {
        let html =
            if letter.body.starts_with('<') { letter.body.to_owned() } else { compose::markdown(letter.body).html() };
        let (_, domain) = letter.from.1.split_once('@').expect("an address");
        let mut message = MessageBuilder::new()
            .message_id(format!("{}@sample.example", letter.id))
            .date((self.now - letter.ago) / 1000)
            .from(letter.from)
            .to(letter.to.clone())
            .subject(letter.subject)
            .html_body(html);
        if !letter.re.is_empty() {
            let ids: Vec<_> = letter.re.iter().map(|id| format!("{id}@sample.example")).collect();
            message = message.in_reply_to(ids[ids.len() - 1].clone()).references(ids);
        }
        if let Some(address) = letter.reply_to {
            message = message.reply_to(address);
        }
        for (name, data) in letter.pictures {
            message = message.inline("image/png", *name, *data);
        }
        for (name, data) in letter.files {
            message = message.attachment(compose::mime_of(name), *name, *data);
        }
        if let Some(address) = letter.list {
            message = message
                .header("List-Id", Raw::new(format!("<{domain}>")))
                .header("List-Unsubscribe", Raw::new(format!("<https://{domain}/unsubscribe>, <mailto:{address}>")))
                .header("List-Unsubscribe-Post", Raw::new("List-Unsubscribe=One-Click"));
        }
        let raw = message.write_to_vec()?;
        let mail = mime::read(&raw, self.now, Held::Whole)
            .ok_or_else(|| Error::Refused("a sample letter is no mail".into()))?;
        let (account, role) = match letter.from.1 {
            mine @ (HOME | WORK | SIDE) => (mine, Role::Sent),
            _ => (letter.blind.unwrap_or(letter.to[0].1), if letter.done { Role::Archive } else { Role::Inbox }),
        };
        let account = self.store.account(account)?.id;
        let flags = Flags { seen: letter.read, flagged: false };
        let letter = store::Letter { flags, old: !letter.stranger, ..store::Letter::new(role, &mail) };
        Ok(self.store.arrive(&account, &letter)?.thread_id)
    }

    fn say<'a>(&self, zh: &'a str, en: &'a str) -> &'a str {
        if self.zh { zh } else { en }
    }

    fn who(&self, friend: Friend) -> Name<'static> {
        if self.zh { friend.zh } else { friend.en }
    }

    /// The user, at one of their addresses.
    fn me(&self, address: &'static str) -> Name<'static> {
        (self.say("李华", "Li Hua"), address)
    }

    /// A letter that asks `guests` to something, the first of whom is the user.
    /// It says what that is called, where it is and what to know about it.
    fn invite(
        &mut self,
        id: &str,
        organizer: Name,
        guests: &[(Name, Option<Answer>)],
        [title, place, notes]: [&str; 3],
        (start, hours, every): (i64, i64, Option<Every>),
        ago: i64,
    ) -> Result<String> {
        let person = |(name, address): Name| Person::new(name, address);
        let coming = [(organizer, Some(Answer::Accepted))];
        let file = meeting::write(
            &Meeting {
                method: Method::Request,
                uid: format!("{id}@sample.example"),
                sequence: 0,
                one: None,
                title: title.into(),
                start,
                end: start + hours * HOUR,
                all_day: false,
                repeats: every.map(|every| Repeats {
                    every,
                    interval: 1,
                    until: None,
                    dates: vec![],
                    rule: String::new(),
                }),
                place: place.into(),
                link: None,
                notes: notes.into(),
                form: false,
                organizer: person(organizer),
                guests: coming
                    .iter()
                    .chain(guests)
                    .map(|(who, answer)| Guest { person: person(*who), answer: *answer, optional: false })
                    .collect(),
                answer: None,
            },
            self.now - ago,
        );
        let subject = format!("{}{title}", self.say("邀请：", "Invitation: "));
        self.put(Letter {
            files: &[("invite.ics", file.as_bytes())],
            ..Letter::new(id, organizer, guests[0].0, &subject, ago, notes)
        })
    }

    /// A day from now, as a letter would call it.
    fn day(&self, days: i64, format: &str) -> String {
        let at = Timestamp::from_millisecond(self.now + days * DAY).unwrap_or_default();
        let at = at.to_zoned_datetime(TimeZone::system());
        let weekday = ["一", "二", "三", "四", "五", "六", "日"][at.weekday().to_monday_zero_offset() as usize];
        at.strftime(format).to_string().replace("周*", &format!("周{weekday}"))
    }

    fn act(&mut self, actor: &Actor, change: Change, threads: &[&str], reason: Option<&str>) -> Result<()> {
        let threads = threads.iter().map(|id| (*id).into()).collect();
        let reason = reason.map(str::to_owned);
        self.store.order::<Outcome>(actor, Command::Act { change, threads, reason }).map(drop)
    }

    fn people(&mut self) -> Result<()> {
        let me = self.me(HOME);
        // Tom, who has been asking Li Hua things since the exam. He and the
        // other pen pals write in English whatever the user speaks.
        self.put(Letter::new("tom-1", me, self.who(TOM), "Come to Beijing", 9 * DAY,
            "Dear Tom,\n\nHow time flies! It has been twelve years since the letter in which I recommended three ways to learn Chinese \
             well, and you have used none of them.\n\nCome and practise. The sofa folds out, and there is a cat downstairs who \
             does not trust anybody yet.\n\nYours,\nLi Hua"))?;
        self.put(Letter { re: &["tom-1"], read: true, ..Letter::new("tom-2", self.who(TOM), me, "Re: Come to Beijing", 4 * DAY,
            "Dear Li Hua,\n\nYour letter made my week. I read it to my mother, who asked whether you are still “so polite”.\n\nI am \
             looking at flights. Is a week too long for your sofa?\n\nTom") })?;
        let (lands, leaves) = (self.day(79, "%-d %B"), self.day(87, "%-d %B"));
        self.put(Letter { re: &["tom-1", "tom-2"], ..Letter::new("tom-3", self.who(TOM), me, "Re: Come to Beijing", 12 * MINUTE, &format!(
            "Dear Li Hua,\n\nIt is done: I land on **{lands} at 10:25**, Terminal 3, and fly home on {leaves}. Three questions before \
             I start packing:\n\n1. Your sofa, or should I take a room near the Drum Tower for a few nights? I snore. My mother says \
             I must tell you.\n2. What do I bring your parents? Last time you said “nothing”, and I have since learned that “nothing” \
             is never the answer.\n3. The Great Wall: which part would *you* go to?\n\nI still have your letter about the Dragon Boat \
             Festival on my fridge.\n\nYours,\nTom")) })?;

        // Work.
        let work = self.me(WORK);
        let noon = self.day(2, self.say("%-m 月 %-d 日（周*）", "%A, %-d %B"));
        let mei = self.put(Letter {
            pictures: &[("signs", SIGNS)],
            files: if self.zh {
                &[("海港博物馆指示牌，两个方案.pdf", SIGNS_PDF)]
            } else {
                &[("Harbour signs, both options.pdf", SIGNS_PDF)]
            },
            ..Letter::new("mei-1", self.who(MEI), work, self.say("博物馆的指示牌，选 A 还是 B？", "Harbour Museum signs: A or B?"), 48 * MINUTE,
                &if self.zh { format!(
                    "<p>李华：</p><p>两个方案都按比例画好了：</p><p><img src=\"cid:signs\" alt=\"两块指示牌并排放着\"></p>\
                     <ul><li><b>A</b> 用博物馆自己的蓝色，一块牌子上放得下两个方向。</li>\
                     <li><b>B</b> 在渡轮上就能看清。我拿纸样去码头站了一会儿，下雨天也看得见。</li></ul>\
                     <p>我偏向 B。印刷厂要我们 <b>{noon}中午</b>前定下来，过了就得再等一个月。</p><p>林梅</p>"
                ) } else { format!(
                    "<p>Hua,</p><p>Both options are drawn up to scale:</p><p><img src=\"cid:signs\" alt=\"The two signs side by side\"></p>\
                     <ul><li><b>A</b> keeps the museum’s blue and fits both directions on one board.</li>\
                     <li><b>B</b> can be read from the ferry. I stood on the pier with a paper one and it works, even in rain.</li></ul>\
                     <p>I lean towards B. The printer needs our answer by <b>noon on {noon}</b>, otherwise we wait another month for a slot.</p>\
                     <p>Mei</p>"
                ) })
        })?;
        let (talk, by) =
            (self.day(147, self.say("%-m 月 %-d 日", "%-d %B")), self.day(15, self.say("%-m 月 %-d 日", "%-d %B")));
        self.put(Letter::new("host-1", self.who(HOST), work, self.say("想请你来厦门讲一讲", "Would you speak in Lisbon?"), 3 * HOUR,
            &if self.zh { format!(
                "李华，你好：\n\n我在办一个小型的年会，叫“路标与地方”，聊的都是人怎么找路。Tom Whitfield 给我看了你们在苏州做的那家医院，\
                 就是再也没人问路的那家。很想请你来讲讲它的故事。\n\n- **{talk}**，厦门，讲 25 分钟，再留一点时间提问\n\
                 - 两百人左右：设计师、建筑师，还有两位很有主见的公交司机\n- 路费、三晚住宿和讲课费都由我们出\n\n\
                 愿意来的话，请在 **{by}**前给我一个题目和两句介绍。\n\n沈若澜"
            ) } else { format!(
                "Dear Hua,\n\nI run *Signs & Places*, a small conference about how people find their way. Tom Whitfield showed me the \
                 hospital you did in Suzhou, the one where nobody asks for directions any more, and I would love you to tell that \
                 story.\n\n- **{talk}**, Lisbon, 25 minutes plus questions\n- About 200 people: designers, architects, two very \
                 opinionated bus drivers\n- We pay for travel, three nights and a fee\n\nIf you are interested, I need a title and two \
                 sentences by **{by}**.\n\nWarmly,\nAmara Okafor"
            ) }))?;
        let invoice = self.say("118 号发票", "Invoice 118");
        let bill = &[(self.say("118 号发票.pdf", "Invoice 118.pdf"), INVOICE)];
        self.put(Letter { files: bill, ..Letter::new("print-1", work, self.who(PRINTER), invoice, 6 * DAY, self.say(
            "韩师傅，\n\n渡口时刻牌的发票在这里。谢谢你们印得这么快。\n\n李华",
            "Dear Jonas,\n\nHere is the invoice for the ferry timetable boards. Thank you for getting them printed so quickly.\n\nLi Hua")) })?;
        let order = &[(self.say("订单 WD-2291.pdf", "Order WD-2291.pdf"), ORDER)];
        self.put(Letter { re: &["print-1"], files: order, ..Letter::new("print-2", self.who(PRINTER), work, &format!("Re: {invoice}"), 21 * HOUR, self.say(
            "小李你好，\n\n会计说这张票入不了账，差两样：抬头要写全称“海迪印刷有限公司”，备注里要有订单号 WD-2291，订单我附上了。麻烦补上重新开一张，这周就能一起付掉。\n\n韩立新",
            "Hello Hua,\n\nour accounting cannot book it, because two things are missing: our VAT number (DE 118 204 774) and the \
             number of our order, which I attach (WD-2291). Could you send it once more with both? Then it goes out with this \
             week’s payments.\n\nBest \
             regards\nJonas Weber")) })?;

        // A few people talking.
        let (leslie, peter) = (self.who(LESLIE), self.who(PETER));
        let all_but = |writer| -> Vec<_> {
            [me, self.who(TOM), leslie, peter].into_iter().filter(|one| *one != writer).collect()
        };
        let (to_leslies, to_peters, to_mine) = (all_but(leslie), all_but(peter), all_but(me));
        let (first, next) = ("Reading group: what next?", "Re: Reading group: what next?");
        self.put(Letter { to: to_leslies.clone(), read: true, ..Letter::new("club-1", leslie, me, first, 3 * DAY,
            "We finished *The Pillow Book* and I refuse to go another month without homework. Suggestions?\n\nLeslie") })?;
        self.put(Letter {
            re: &["club-1"],
            to: to_peters,
            read: true,
            ..Letter::new(
                "club-2",
                peter,
                me,
                next,
                3 * DAY - 2 * HOUR,
                "Something short, please. I read on the tram and the tram got faster.\n\nPeter",
            )
        })?;
        self.put(Letter {
            re: &["club-1", "club-2"],
            to: to_mine,
            ..Letter::new(
                "club-3",
                me,
                me,
                next,
                2 * DAY,
                "Lu Xun’s short stories? Three pages each, and you will argue about them for a week.\n\nLi Hua",
            )
        })?;
        self.put(Letter { re: &["club-1", "club-2", "club-3"], to: to_leslies, ..Letter::new("club-4", leslie, me, next, 26 * HOUR,
            "Lu Xun it is. A week on Sunday, my kitchen, seven o’clock. Peter brings the dumplings he keeps talking about.\n\nLeslie") })?;

        // Home.
        self.put(Letter { pictures: &[("cat", CAT)], ..Letter::new("cat-1", self.who(YANG), me, self.say("楼下那只狸花猫", "The tabby downstairs"),
            2 * HOUR, self.say(
            "<p>它今天终于肯让我摸了，就一下，然后瞪了我五分钟。</p><p><img src=\"cid:cat\" alt=\"墙头上的狸花猫\"></p>\
             <p>物业说要给院里的猫登记，得有个名字。我投“李华”一票：写信那么客气，瞪人也那么客气。</p><p>周扬</p>",
            "<p>It let me stroke it today. Once, and then it glared at me for five minutes.</p><p><img src=\"cid:cat\" alt=\"A tabby cat on a wall\"></p>\
             <p>The house is making a list of all the cats in the yard, so this one needs a name. I vote for “Li Hua”: as polite as your letters, \
             and it glares just as politely.</p><p>Yang</p>")) })?;
        self.put(Letter { read: true, ..Letter::new("aunt-1", self.who(AUNT), me, self.say("你妈生日，你几号回来", "Your mother’s birthday"), 25 * HOUR, self.say(
            "你妈说你又没订票。她今年六十，你提前两天回来，帮我包饺子。\n\n去年的蛋糕是你姨夫订的，上面写了岁数，你妈到现在还提。今年你来订，别写岁数。\n\n小姨",
            "Your mother says you have not bought your ticket. She turns sixty, so come two days early and help me with the dumplings.\n\nYour uncle ordered \
             the cake last year and had her age written on it. She still brings it up. This year you order it, and no numbers.\n\nAuntie")) })?;
        self.put(Letter::new("table-1", leslie, me, "Table manners (urgent)", 5 * HOUR,
            "Li Hua, help.\n\nI am having dinner at a Chinese friend’s parents’ on Saturday, and I remember that you once wrote me \
             **a whole letter** about this. Something about chopsticks and rice, and who sits down first? I have turned the house \
             upside down and I cannot find it.\n\nDo you still have it?\n\nLeslie"))?;

        // Later.
        let (ends, tell) =
            (self.day(62, self.say("%-m 月底", "%B")), self.day(20, self.say("%-m 月 %-d 日", "%-d %B")));
        let lease = self.put(Letter { read: true, ..Letter::new("lease-1", self.who(CHEN), me, self.say("302 续租", "Your lease, flat 302"), 5 * DAY,
            &if self.zh {
                format!("小李，房子{ends}到期，房租不涨。想续的话 {tell}前告诉我，合同我带过去。水龙头还漏水吗？还漏的话，我顺便带师傅来。\n\n陈师傅")
            } else {
                format!("Your lease ends at the end of {ends}. The rent stays as it is. If you want to go on, tell me by {tell} and I will bring \
                         the papers. Does the tap still drip? Then I will bring the plumber as well.\n\nMr Chen")
            }) })?;
        let photos = self.put(Letter { read: true, ..Letter::new("photos-1", peter, me, "The photos from Chengdu", 6 * DAY,
            "All 214 of them, once my brother gives me the disk back. Remind me if you do not hear from me.\n\nPeter") })?;
        let morning = when::parse(&self.day(11, "%Y-%m-%d 9:00"), self.now, &TimeZone::system())?;
        self.act(&Actor::User, Change::Later { until: Some(morning) }, &[&lease], None)?;
        self.act(&Actor::User, Change::Later { until: None }, &[&photos], None)?;
        self.act(&Actor::User, Change::Pin, &[&mei], None)?;

        // What an agent made of the morning's mail.
        let note = if self.zh {
            format!("{noon}中午前要你定 A 还是 B，林梅偏向 B")
        } else {
            format!("Decide by noon on {noon}. Mei leans towards B")
        };
        let claude = Actor::Agent("claude-code".into());
        let morning = Filter { part: Some(Part::People), limit: 7, ..Filter::default() };
        let read = self.store.threads(&morning)?.into_iter().map(|thread| Reading::Open(thread.id));
        let read = std::iter::once(Reading::List(View::Inbox)).chain(read).collect();
        self.store.note_readings(&claude, read)?;
        let reason = self.say("早上过一遍收件箱", "Going through the inbox this morning").to_owned();
        self.act(&claude, Change::Note { text: note }, &[&mei], Some(&reason))
    }

    fn invitations(&mut self) -> Result<()> {
        let at =
            |days, hour| when::parse(&self.day(days, &format!("%Y-%m-%d {hour}:00")), self.now, &TimeZone::system());
        // “A week on Sunday”, she wrote yesterday.
        let yesterday: i64 = self.day(-1, "%u").parse().unwrap_or(1);
        let (walk, dinner) = (at(1, 15)?, at(13 - yesterday % 7, 19)?);
        self.invite(
            "walk-1",
            self.who(MEI),
            &[(self.me(WORK), None), (self.who(PRINTER), Some(Answer::Tentative))],
            [
                self.say("带着纸样去码头", "The pier, with the paper signs"),
                self.say("海港博物馆，2 号码头", "Harbour Museum, pier 2"),
                self.say(
                    "我带两块纸样，你带雨伞。15:20 有一班渡轮，我们坐到对岸再回头看。",
                    "I bring both paper signs, you bring an umbrella. There is a ferry at 15:20: we cross, and look back from the other side.",
                ),
            ],
            (walk, 1, None),
            38 * MINUTE,
        )?;
        self.invite(
            "club-5",
            self.who(LESLIE),
            &[
                (self.me(HOME), None),
                (self.who(PETER), Some(Answer::Accepted)),
                (self.who(TOM), Some(Answer::Declined)),
            ],
            [
                "Reading group: Lu Xun",
                "Leslie’s kitchen",
                "Read three stories, argue about one. Peter brings the dumplings.",
            ],
            (dinner, 3, Some(Every::Month)),
            25 * HOUR,
        )?;
        Ok(())
    }

    fn machines(&mut self) -> Result<()> {
        let me = self.me(HOME);
        let parcels = self.say("小蜂快递", "Parcel Post");
        self.put(Letter::new("code-1", (parcels, "noreply@parcelpost.example"), me, self.say("你的登录验证码", "Your sign-in code"), 2 * MINUTE, self.say(
            "有人正在登录小蜂快递，应该就是你。\n\n验证码是\n\n**482 913**\n\n十分钟内有效。我们不会向你索要验证码。",
            "Someone, most likely you, is signing in to Parcel Post.\n\nYour verification code is\n\n**482 913**\n\nIt works for ten minutes. \
             We will never ask you for it.")))?;
        self.put(Letter { list: Some("out@parcelpost.example"), ..Letter::new("parcel-1", (parcels, "delivery@parcelpost.example"), me,
            self.say("你的包裹今天送到", "Out for delivery today"), 90 * MINUTE, self.say(
            "**海迪印刷**寄来的包裹已经装车，14:00 到 17:00 之间送到。\n\n家里没人的话，会放在楼下面包店。",
            "A parcel from **Weber Druck** is on the van and should reach you between 14:00 and 17:00.\n\nNobody home? It goes to the \
             bakery downstairs.")) })?;
        let lang = self.say("zh-CN", "en");
        let rail = self.say("铁路订票", "Rail Tickets");
        let ticket = format!(
            include_str!("../sample/ticket.html"),
            lang = lang,
            name = rail,
            booking = self.say("订单 RT-4471-K", "Booking RT-4471-K"),
            picture = self.say("一列火车从湖上的桥开过", "A train on a bridge over a lake"),
            title = self.say("去杭州的票订好了", "You are going to Hangzhou"),
            day = self.day(9, self.say("%-m 月 %-d 日（周*）", "%A, %-d %B")),
            from = self.say("北京南", "Beijing South"),
            to = self.say("杭州东", "Hangzhou East"),
            length = self.say("4 小时 28 分", "4 h 28 min"),
            passenger = self.say("乘客", "Passenger"),
            me = me.0,
            carriage = self.say("车厢", "Carriage"),
            seat = self.say("座位", "Seat"),
            place = self.say("12F，靠窗", "12F, by the window"),
            note = self.say(
                "带好订票时用的身份证。<br>开车前两分钟停止检票。",
                "Bring the ID you booked with.<br>The gate closes two minutes before departure.",
            ),
            change = self.say("改签或退票", "Change or cancel"),
        );
        self.put(Letter {
            pictures: &[("train", TRAIN)],
            reply_to: Some("noreply@railtickets.example"),
            ..Letter::new(
                "train-1",
                (rail, "booking@railtickets.example"),
                me,
                self.say("订票成功：北京南到杭州东", "Booked: Beijing South to Hangzhou East"),
                4 * HOUR,
                &ticket,
            )
        })?;
        let forge = self.me(SIDE);
        self.put(Letter { list: Some("out@forge.example"), ..Letter::new("forge-1", ("Nils Berg", "notifications@forge.example"), forge,
            "[paperboat] Fix the crash when a list is empty (#214)", 6 * HOUR,
            "Nils Berg wants to merge 2 commits into `main`.\n\nFixes #209. The row height was read before there was a row. I added a test \
             that fails without the change.\n\n[View it on Forge](https://forge.example/paperboat/pull/214)") })?;
        self.put(Letter { list: Some("out@forge.example"), ..Letter::new("forge-2", ("Forge", "notifications@forge.example"), forge,
            "[paperboat] All checks passed on main", 7 * HOUR,
            "`test`, `lint` and `package` passed in 3 min 12 s.\n\n[See the run](https://forge.example/paperboat/runs/881)") })?;
        let margin = self.say("周日边栏", "The Sunday Margin");
        let title = self.say("没人写信了（其实有）", "Nobody writes letters any more (they do)");
        let newsletter = format!(
            include_str!("../sample/newsletter.html"),
            lang = lang,
            name = margin,
            number = self.say("第 86 期", "No. 86"),
            picture = self.say("绿色山丘上的两个信封", "Two envelopes over green hills"),
            title = title,
            first = self.say(
                "我家那条街的邮局春天关了门。到了秋天，墙上原来的位置多了一个红箱子，是隔壁修鞋的阿姨装的，每天五点她自己来开。她说：“老有人拿着信封过来，站在那儿，怪可怜的。”",
                "The post office in my street closed in the spring. In the autumn a red box appeared on the wall where it had been, put up \
                 by the woman who runs the shoe repair next door. She empties it herself at five. “People kept coming with envelopes,” she \
                 told me, “and they looked so lost.”",
            ),
            letters = self.say("封信", "letters"),
            postcards = self.say("张明信片", "postcards"),
            glove = self.say("只手套", "glove"),
            second = self.say(
                "这周我数了数：十一封信，两张明信片，还有一只手套，谁也说不清是怎么回事。信之所以是信，是因为有人专门为它坐了下来。读到第二句你就感觉得到：客套话说完了，他开始跟你说事了。",
                "I counted this week: eleven letters, two postcards and, for reasons nobody can explain, a single glove. What makes a letter \
                 a letter is that somebody sat down for it. You can feel it in the second sentence, where they stop saying hello and start \
                 telling you something.",
            ),
            homework = self.say("这周的作业", "This week’s homework"),
            third = self.say(
                "给一个想不到会收到信的人写一封。别写“祝一切都好”，跟他说说那只手套。",
                "Write to one person who does not expect it. Do not say you hope they are well. Tell them about the glove.",
            ),
            why = self.say(
                "你在 2024 年的一场读书会上订了这份周刊。",
                "You get this because you signed up at a reading in 2024.",
            ),
            leave = self.say("退订", "Unsubscribe"),
        );
        self.put(Letter {
            list: Some("out@sundaymargin.example"),
            pictures: &[("letters", LETTERS)],
            ..Letter::new("margin-1", (margin, "ada@sundaymargin.example"), me, title, 9 * HOUR, &newsletter)
        })?;
        let bakery = self.say("街角面包店", "Corner Bakery");
        let receipt = format!(
            include_str!("../sample/receipt.html"),
            lang = lang,
            name = bakery,
            number = self.say("小票 0386 号", "Receipt 0386"),
            picture = self.say("遮阳篷下的面包", "Bread under an awning"),
            flatbreads = self.say("芝麻烧饼 2 个", "2 sesame flatbreads"),
            loaf = self.say("核桃面包 1 个", "1 walnut loaf"),
            total = self.say("合计", "Total"),
            card = self.say("用尾号 0417 的银行卡支付", "Paid by card ending in 0417"),
            thanks = self.say(
                "李华，谢谢惠顾。<br>早上七点开门，卖完为止。",
                "Thank you, Li Hua.<br>We open at seven and close when the bread is gone.",
            ),
        );
        self.put(Letter {
            pictures: &[("bread", BREAD)],
            ..Letter::new(
                "bakery-1",
                (bakery, "receipts@cornerbakery.example"),
                me,
                self.say("你的小票：¥64.00", "Your receipt: ¥64.00"),
                23 * HOUR,
                &receipt,
            )
        })?;
        let shop = self.say("纸墨铺子", "Paper & Ink");
        let advert = format!(
            include_str!("../sample/advert.html"),
            lang = lang,
            name = self.say(shop, "Paper &amp; Ink"),
            picture = self.say("冬夜的书桌，猫在台灯下睡着了", "A writing table on a winter night, with a cat asleep under the lamp"),
            title = self.say("夜长了，正好写信", "Paper for long evenings"),
            text = self.say(
                "冬天的信纸到了：厚一点，糙一点，手还没挪过去，墨就干了。左撇子也放心写。",
                "The winter sheets are thicker and a little rough, and the ink is dry before your hand gets there. Even the left one.",
            ),
            button = self.say("看看冬天的信纸", "See the winter paper"),
            sheets = self.say("信纸，50 张", "Letter paper, 50 sheets"),
            envelopes = self.say("衬花信封，20 个", "Lined envelopes, 20"),
            ink = self.say("夜蓝墨水，30 毫升", "Night blue ink, 30 ml"),
            gift = self.say("周日之前下单，送一支红色火漆。", "Every order until Sunday comes with a stick of red sealing wax."),
            shop = self.say(
                "灯笼巷 5 号，十点到六点，周一休息",
                "5 Lantern Lane, open from ten to six, closed on Mondays",
            ),
            leave = self.say("退订", "Unsubscribe"),
        );
        let goods = [("desk", DESK), ("sheets", SHEETS), ("envelopes", ENVELOPES), ("ink", INK)];
        self.put(Letter {
            list: Some("out@paperandink.example"),
            pictures: &goods,
            ..Letter::new(
                "paper-1",
                (shop, "hello@paperandink.example"),
                me,
                self.say("冬天的信纸到了", "The winter paper is here"),
                26 * HOUR,
                &advert,
            )
        })?;
        let month = self.day(-30, self.say("%-m 月", "%B"));
        let (statement, where_to) = if self.zh {
            (
                format!("{month}账单出来了"),
                format!("{month}的账单在 App 的“文件”里。\n\n我们不会把它附在邮件里，因为邮件在路上可能被别人看到。"),
            )
        } else {
            (
                format!("Your {month} statement is ready"),
                format!(
                    "Your statement for {month} is in the app under Documents.\n\nWe do not attach it, because mail can be read on the way."
                ),
            )
        };
        self.put(Letter::new(
            "bank-1",
            (self.say("海港银行", "Harbour Bank"), "statements-noreply@harbourbank.example"),
            me,
            &statement,
            28 * HOUR,
            &where_to,
        ))?;
        self.put(Letter { list: Some("out@smalltools.example"), ..Letter::new("tools-1", ("Small Tools", "weekly@smalltools.example"), forge,
            "Small Tools 112: programs that do one thing", 2 * DAY,
            "- **tally** counts things in a text file and stops there\n- **fold** folds long lines, properly this time\n- **moss** turns a folder \
             of notes into a site, slowly and on purpose\n\nTwo of the three were written by one person in one weekend. That is the whole newsletter.") })?;
        Ok(())
    }

    fn strangers(&mut self) -> Result<()> {
        self.put(Letter { stranger: true, ..Letter::new("yuki-1", ("Yuki Tanaka", "yuki@tanaka.example"), self.me(HOME), "Are you the Li Hua?", 70 * MINUTE,
            "Hello,\n\nI teach English in Osaka. My students are convinced that the Li Hua in their textbook is a real person who never gets \
             an answer, and they would like to write one.\n\nIf you are that Li Hua, may I send you twenty-six letters?\n\nYuki Tanaka") })?;
        self.put(Letter { stranger: true, ..Letter::new("rex-1", (self.say("乔远", "Rex Calloway"), "rex@pipelinepros.example"), self.me(WORK),
            self.say("李华老师，耽误您一分钟", "Quick question, Hua"), 5 * HOUR, self.say(
            "李华老师您好！\n\n关注贵司很久了，在导视这个赛道做得特别棒！我们专门帮设计公司拿客户，每个月保底 30 个精准线索。\n\n\
             周二方便占用您 15 分钟吗？\n\n乔远\n客源加速器",
            "Hi Hua,\n\nLoved what Northlane is doing in the signage space! We help studios like yours book 30+ qualified meetings a month.\n\n\
             Worth a quick 15 minutes on Tuesday?\n\nRex\nPipeline Pros")) })?;
        self.put(Letter {
            stranger: true,
            list: Some("out@dailygrowth.example"),
            ..Letter::new(
                "growth-1",
                (self.say("每日增长", "Daily Growth"), "team@dailygrowth.example"),
                self.me(SIDE),
                self.say("欢迎加入！先送你 10 条增长秘籍", "You’re in! Your first 10 growth hacks"),
                8 * HOUR,
                self.say(
                    "欢迎！以后每天早上六点，我们会送你一条谁也没要过的增长秘籍。",
                    "Welcome aboard! Every day at 6 a.m. we will send you one growth hack that nobody asked for.",
                ),
            )
        })?;
        Ok(())
    }

    /// Everything that is finished, so there is something to look back at.
    fn done(&mut self) -> Result<()> {
        // Its id, who wrote it, the account, how many days ago, the subject and the text.
        type Old<'a> = (&'a str, Name<'a>, &'static str, i64, &'a str, &'a str);
        let old: &[Old] = &[
            ("old-mei-1", self.who(MEI), WORK, 7, self.say("渡口的时刻牌装好了", "Ferry timetable boards are up"), self.say(
                "今天早上装上去的。一位大爷把整块牌子看完，点点头，赶上了船。我觉得这是我们收到过的最好的评价。",
                "They went up this morning. An old man read the whole board, nodded and caught his ferry. I think that is the best review we have ever had.")),
            ("old-amy-1", self.who(AMY), HOME, 8, "Thank you for the tea",
                "It arrived in one piece and the whole office smells of it. My turn next."),
            ("old-print-1", self.who(PRINTER), WORK, 10, self.say("时刻牌的样张", "Proofs for the timetable boards"), self.say(
                "样张跟包裹一起寄出去了，附件里也有一份。4 号牌的蓝色请拿到太阳底下看一眼。\n\n韩立新",
                "The proofs are in the parcel, and here as files. Please check the blue on board 4 in daylight.\n\nJonas")),
            ("old-gym-1", (self.say("湖畔游泳馆", "Lakeside Pool"), "booking@lakesidepool.example"), HOME, 11,
                self.say("泳道订好了：周二 7:00", "Your lane is booked: Tuesday 7:00"), self.say("3 号泳道，周二 7:00 到 7:45。", "Lane 3, Tuesday, 7:00 to 7:45.")),
            ("old-yang-1", self.who(YANG), HOME, 12, self.say("周六羽毛球", "Badminton on Saturday"), self.say(
                "还是老地方，下午三点。这次你带球，上次那筒是我买的。",
                "Same place, three o’clock. You bring the shuttlecocks this time, the last tube was mine.")),
            ("old-forge-1", ("Forge", "notifications@forge.example"), SIDE, 13, "[paperboat] Release 2.4.0 is out",
                "Published by you. 14 downloads in the first hour."),
            ("old-lib-1", (self.say("市图书馆", "City Library"), "noreply@citylibrary.example"), HOME, 14,
                self.say("两本书周五到期", "Two books are due back on Friday"), self.say(
                "《枕草子》和《屋顶图鉴》。每本可以续借一次。",
                "*The Pillow Book* and *A Field Guide to Roofs*. You can renew each of them once.")),
            ("old-aunt-1", self.who(AUNT), HOME, 15, self.say("给你寄了点东西", "A parcel from home"), self.say(
                "两瓶辣椒酱，一包核桃。辣椒酱放冰箱，核桃别放冰箱。",
                "Two jars of chilli sauce and a bag of walnuts. The sauce goes in the fridge, the walnuts do not.")),
            ("old-peter-1", self.who(PETER), HOME, 17, "Tram number 11",
                "They have painted it yellow. I thought you should know before you read it in the news."),
            ("old-hotel-1", (self.say("海景酒店", "Hotel Miramar"), "reservations@hotelmiramar.example"), WORK, 19,
                self.say("青岛两晚，订好了", "Your stay in Porto"), self.say(
                "住两晚，含早餐。正门十二点关，后门不关。",
                "Two nights, breakfast included. The front door closes at midnight, but the back door does not.")),
            ("old-tom-1", self.who(TOM), HOME, 21, "The Tang poem",
                "I learned it by heart, as you recommended. My neighbour thought I was on the phone."),
            ("old-mei-2", self.who(MEI), WORK, 22, self.say("去博物馆看场地的记录", "Notes from the museum visit"), self.say(
                "三件我们原来不知道的事：\n\n1. 大家走的不是正门。\n2. 所有人都去问存包处的大叔。\n3. 大叔明年退休。",
                "Three things we did not know:\n\n1. The main entrance is not the one people use.\n2. Everybody asks the man at the cloakroom.\n3. He is retiring next year.")),
            ("old-shop-1", (self.say("纸墨铺子", "Paper & Ink"), "orders@paperandink.example"), HOME, 24,
                self.say("5512 号订单已发货", "Order 5512 is on its way"), self.say("信封一盒，米白色，100 个。", "One box of envelopes, cream, 100 pieces.")),
            ("old-leslie-1", self.who(LESLIE), HOME, 26, "Your recipe for tomato and egg",
                "It worked. It worked so well that my flatmate now introduces it as hers."),
            ("old-rail-1", (self.say("铁路订票", "Rail Tickets"), "booking@railtickets.example"), WORK, 27,
                self.say("订票成功：杭州东到苏州", "Booked: Hangzhou East to Suzhou"), self.say("G7520，3 车 4A 号。", "G7520, carriage 3, seat 4A.")),
            ("old-amy-2", self.who(AMY), HOME, 30, "A question about chopsticks",
                "My son wants to know whether left-handed people sit at the corner of the table on purpose."),
            ("old-tools-1", ("Small Tools", "weekly@smalltools.example"), SIDE, 33, "Small Tools 109: clocks",
                "Four clocks for the terminal, one of them wrong on purpose."),
            ("old-chen-1", self.who(CHEN), HOME, 36, self.say("水表", "The water meter"), self.say(
                "明天上午有人来抄水表，家里没人的话把数字拍给我。",
                "Someone comes to read the meter tomorrow morning. If nobody is in, send me a photo of the number.")),
            ("old-yang-2", self.who(YANG), HOME, 41, self.say("那家面馆关了", "The noodle place has closed"), self.say(
                "门口贴了张纸：“回老家了，谢谢各位。”下次得换地方了。",
                "There was a note on the door: “Gone home. Thank you, everybody.” We need a new place.")),
            ("old-peter-2", self.who(PETER), HOME, 48, "Happy birthday from the tram",
                "The whole carriage signed a card. I will bring it when I come."),
        ];
        let signs = (self.say("时刻牌样张.pdf", "Timetable boards, proofs.pdf"), BOARDS);
        let blue = (self.say("4 号牌的蓝色.png", "The blue on board 4.png"), BLUE);
        let pier = (self.say("今早的渡口.png", "The pier this morning.png"), PIER);
        for (id, from, to, days, subject, body) in old {
            // Not all at the same hour of the day.
            let ago = days * DAY + (days * 7 % 11) * HOUR + (days * 13 % 60) * MINUTE;
            let letter = Letter::new(id, *from, self.me(to), subject, ago, body);
            let files: &[_] = match *id {
                "old-print-1" => &[signs, blue],
                "old-mei-1" => &[pier],
                _ => &[],
            };
            self.put(Letter { files, read: true, done: true, ..letter })?;
        }
        // Who brought two people together is spared what those go on to write.
        self.put(Letter {
            blind: Some(HOME),
            read: true,
            done: true,
            ..Letter::new(
                "old-leslie-2",
                self.who(LESLIE),
                self.who(PETER),
                "The yellow tram",
                16 * DAY,
                "Thank you for the introduction, Li Hua. I am moving you to Bcc, to spare your inbox.\n\nPeter, may I come and \
                 see it on Saturday?\n\nLeslie",
            )
        })?;
        let kept: [(_, &[&str]); 4] = [
            (
                self.say("笔友", "Pen pals"),
                &["old-amy-1", "old-peter-1", "old-tom-1", "old-leslie-1", "old-amy-2", "old-peter-2"],
            ),
            (self.say("票据", "Receipts"), &["old-gym-1", "old-shop-1"]),
            (self.say("出行", "Travel"), &["old-hotel-1", "old-rail-1"]),
            (self.say("海港博物馆", "Harbour Museum"), &["old-mei-2"]),
        ];
        for (folder, letters) in kept {
            let ids = letters.iter().map(|id| Ok(self.message(id)?.thread_id)).collect::<Result<Vec<_>>>()?;
            let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
            self.act(&Actor::User, Change::File { folder: folder.to_owned(), new: false }, &ids, None)?;
        }
        for id in ["old-aunt-1", "old-mei-2", "old-leslie-1"] {
            let id = self.message(id)?.thread_id;
            self.act(&Actor::User, Change::Pin, &[&id], None)?;
        }
        Ok(())
    }

    /// What agents did, and what they left to the user.
    fn agents(&mut self) -> Result<()> {
        for name in ["claude-code", "codex"] {
            self.store.order::<()>(&Actor::Agent(name.into()), Command::Meet)?;
        }

        let (claude, codex) = (Actor::Agent("claude-code".into()), Actor::Agent("codex".into()));
        let over = [
            (
                (self.say("小蜂快递", "Parcel Post"), "delivery@parcelpost.example"),
                HOME,
                self.say("已签收：纸墨铺子寄来的包裹", "Delivered: your parcel from Paper & Ink"),
                self.say("15:42 放在了楼下面包店。", "Left with the bakery downstairs at 15:42."),
            ),
            (
                (self.say("海港银行", "Harbour Bank"), "statements-noreply@harbourbank.example"),
                HOME,
                self.say("银行卡支付 ¥64.00", "Card payment: ¥64.00"),
                self.say("街角面包店，尾号 0417 的银行卡。", "Corner Bakery, card ending in 0417."),
            ),
            (
                ("Forge", "notifications@forge.example"),
                SIDE,
                "[paperboat] All checks passed on fix-empty-list",
                "`test`, `lint` and `package` passed in 3 min 5 s.",
            ),
            (
                (self.say("湖畔游泳馆", "Lakeside Pool"), "booking@lakesidepool.example"),
                HOME,
                self.say("收据：5 号泳道", "Receipt: lane 5"),
                self.say("7:00 到 7:45，已从次卡里扣掉一次。", "7:00 to 7:45, one swim taken off your card."),
            ),
        ];
        let mut tidied = vec![];
        for (i, (from, to, subject, body)) in over.into_iter().enumerate() {
            let ago = (30 + 7 * i as i64) * HOUR;
            tidied.push(self.put(Letter::new(&format!("tidy-{i}"), from, self.me(to), subject, ago, body))?);
        }
        let ids: Vec<&str> = tidied.iter().map(String::as_str).collect();
        let why = self.say("已送达、已付款、已通过的通知", "All about things that are already over").to_owned();
        self.act(&claude, Change::Done, &ids, Some(&why))?;

        let why = self
            .say(
                "沙发是你信里答应过的，去金山岭是我的建议",
                "You offered him the sofa yourself. Jinshanling is my suggestion",
            )
            .to_owned();
        self.answer(
            &claude,
            "tom-3",
            "Dear Tom,\n\nThe sofa, of course. The cat downstairs snores too, and nobody has complained.\n\nFor my parents: tea is safe, \
             anything from your mother’s kitchen is better. Say it is from her.\n\nFor the Wall I would go to Jinshanling, on a weekday, \
             early. It is two hours away and worth every minute.\n\nI will be at Terminal 3, holding a sign with your name spelled \
             correctly this time.\n\nYours,\nLi Hua",
            &why,
        )?;
        if self.zh {
            let day = self.day(9, "%-m 月 %-d 日");
            let body = format!(
                "小姨：\n\n票订好了，{day}早上九点的车，下午一点半到。\n\n蛋糕我来订，保证不写岁数。饺子馅照旧，韭菜鸡蛋和白菜猪肉各一半，行吗？\n\n华"
            );
            self.store.note_readings(&claude, vec![Reading::Search("订票".into())])?;
            self.answer(&claude, "aunt-1", &body, "日期和时间来自今天的订票确认信，饺子馅是我猜的")?;
        } else {
            let print = Reading::Open(self.message("print-2")?.thread_id);
            self.store.note_readings(&codex, vec![Reading::Search("invoice 118".into()), print])?;
            self.answer(
                &codex,
                "print-2",
                "Dear Jonas,\n\nSorry, I left both out. Your VAT number is DE 118 204 774 and the order is WD-2291, and you will have \
                 the invoice with both on it today.\n\nLi Hua",
                "Both numbers are from his letter",
            )?;
        }

        let club = self.message("club-5")?;
        let read = vec![Reading::Search("reading group".into()), Reading::Open(club.thread_id.clone())];
        self.store.note_readings(&claude, read)?;
        let write = self.store.answer(&club, Answer::Accepted)?;
        let why = self
            .say("前四次你都去了，那几天也没有别的安排", "You went to the last four, and nothing else is on that day");
        self.offer(&claude, write, why)?;

        // The user was halfway through a letter of their own.
        let account = self.store.account(HOME)?.id;
        let (name, address) = self.who(AMY);
        let write = Write {
            account_id: account,
            kind: DraftKind::New,
            message_id: None,
            from: HOME.into(),
            to: vec![Person::new(name, address)],
            cc: vec![],
            bcc: vec![],
            subject: "Left-handed at the table".into(),
            body: "Dear Amy,\n\nTell your son he is right, and that ".into(),
            files: vec![],
            signature: None,
            answer: None,
            remind_at: None,
        };
        self.store.order::<Draft>(&Actor::User, Command::Write { over: None, write, reason: None })?;

        // None of this happened in the last second, and what the user did to
        // set the scene is nobody's business.
        let db = &self.store.db;
        db.execute("DELETE FROM activity WHERE agent IS NULL", [])?;
        db.execute(
            "UPDATE activity SET at = ?1 - ?2 * (3 + (SELECT max(row) FROM activity) - row)",
            [self.now, MINUTE],
        )?;
        db.execute("UPDATE activity SET at = at - ?1 WHERE verb = 'done'", [2 * HOUR])?;
        Ok(())
    }

    /// A reply an agent wrote.
    fn answer(&mut self, agent: &Actor, id: &str, body: &str, reason: &str) -> Result<()> {
        let message = self.message(id)?;
        self.offer(agent, Write { body: body.into(), ..self.store.reply(&message, false)? }, reason)
    }

    /// A letter an agent wrote and left to the user.
    fn offer(&mut self, agent: &Actor, write: Write, reason: &str) -> Result<()> {
        self.store.order::<Draft>(agent, Command::Write { over: None, write, reason: Some(reason.into()) }).map(drop)
    }

    fn message(&self, id: &str) -> Result<Message> {
        let id: String = self.store.db.query_row(
            "SELECT id FROM messages WHERE rfc_id = ?",
            [format!("{id}@sample.example")],
            |row| row.get(0),
        )?;
        self.store.message(&id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Kind,
        store::{Filter, Part, View},
    };

    #[test]
    fn the_sample_shows_every_part_of_the_app() {
        for zh in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let mut store = Store::open(dir.path()).unwrap();
            fill(&mut store, zh, Some(("Hello", "I am **Li Hua**."))).unwrap();
            let list = |view, part| store.threads(&Filter { view, part, limit: 100, ..Filter::default() }).unwrap();
            let counts = store.counts(None).unwrap();
            assert_eq!((counts.later, counts.screener, counts.drafts), (2, 3, 1));
            assert_eq!(counts.waiting, 3);
            assert_eq!((counts.people, counts.invitations, counts.notices, counts.newsletters), (8, 2, 6, 3));
            assert_eq!(list(View::Inbox, Some(Part::People)).len(), 8);
            let done = list(View::Done, None);
            assert_eq!((done.len(), &*done[0].subject), (26, "Hello"));
            assert_eq!(list(View::Pinned, None).len(), 4);
            assert_eq!(list(View::Folder(if zh { "出行" } else { "Travel" }.into()), None).len(), 2);
            let codes = list(View::Inbox, Some(Part::Codes));
            assert_eq!((codes.len(), codes[0].kind, codes[0].code.as_deref()), (1, Kind::Code, Some("482913")));
            assert!(store.activity(&Actor::User, true, 50).unwrap().iter().all(|a| a.at < crate::now()));
            assert!(fill(&mut store, zh, None).is_err());
        }
    }
}
