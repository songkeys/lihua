//! A mailbox to look around in: Li Hua, years after school, still writing to
//! the pen pals from the exam. Everyone in it is invented, and every address
//! ends in `.example`, which reaches nobody.
//!
//! The letters go in the way real mail does, as raw messages through
//! [`mime::read`] and [`Store::arrive`].

use std::path::PathBuf;

use jiff::{Timestamp, tz::TimeZone};
use mail_builder::{MessageBuilder, headers::raw::Raw};
use serde_json::Map;

use crate::{
    Draft, DraftKind, Error, Held, Level, Message, Person, Result, Role, Store, compose, mime,
    store::{self, Actor, Change, Command, Outcome, Sending, Write, data_dir},
    when,
};

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

const HOME: &str = "lihua@letters.example";
const WORK: &str = "hua@northlane.example";
const SIDE: &str = "lihua@paperboat.example";

const CAT: &[u8] = include_bytes!("../sample/cat.png");
const SIGNS: &[u8] = include_bytes!("../sample/signs.png");
const SIGNS_PDF: &[u8] = include_bytes!("../sample/signs.pdf");
const LETTERS: &[u8] = include_bytes!("../sample/letters.png");

/// Where the sample is, made if it is not there or cannot be read: another
/// version of Lihua may have made it.
pub fn open(zh: bool) -> Result<PathBuf> {
    let dir = data_dir()?.join("sample");
    let mut store = Store::open(&dir).or_else(|_| {
        std::fs::remove_dir_all(&dir)?;
        Store::open(&dir)
    })?;
    if store.accounts()?.is_empty() {
        fill(&mut store, zh)?;
    }
    Ok(dir)
}

/// Fills an empty store with the sample mailbox. What agents say in it is in
/// the user's language: Chinese for `zh`, otherwise English.
pub fn fill(store: &mut Store, zh: bool) -> Result<()> {
    if !store.accounts()?.is_empty() {
        return Err(Error::Refused("this mailbox is not empty".into()));
    }
    for (email, label) in [
        (HOME, if zh { "个人" } else { "Personal" }),
        (WORK, if zh { "工作" } else { "Work" }),
        (SIDE, if zh { "开源" } else { "Side project" }),
    ] {
        let id = store.add_account(email, "Li Hua", label, None)?.id;
        if email == WORK {
            let signature = "Li Hua\nNorthlane, wayfinding and signs".into();
            let change = Map::from_iter([("signature".to_owned(), signature)]);
            store.order::<()>(&Actor::User, Command::UpdateAccount { id, change })?;
        }
    }
    let mut sample = Sample { store, now: crate::now(), zh };
    sample.done()?;
    sample.people()?;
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
    from: (&'a str, &'a str),
    to: Vec<(&'a str, &'a str)>,
    subject: &'a str,
    ago: i64,
    /// Markdown, or HTML when it starts with a tag.
    body: &'a str,
    re: &'a [&'a str],
    pictures: &'a [(&'a str, &'a [u8])],
    files: &'a [(&'a str, &'a [u8])],
    /// The address to unsubscribe at, for lists.
    list: Option<&'a str>,
    /// From someone who never wrote before.
    stranger: bool,
    read: bool,
    done: bool,
}

impl<'a> Letter<'a> {
    fn new(
        id: &'a str,
        from: (&'a str, &'a str),
        to: &'a str,
        subject: &'a str,
        ago: i64,
        body: &'a str,
    ) -> Letter<'a> {
        let name = PEOPLE.iter().find(|person| person.1 == to).map_or("Li Hua", |person| person.0);
        Letter {
            id,
            from,
            to: vec![(name, to)],
            subject,
            ago,
            body,
            re: &[],
            pictures: &[],
            files: &[],
            list: None,
            stranger: false,
            read: false,
            done: false,
        }
    }
}

const TOM: (&str, &str) = ("Tom Whitfield", "tom@whitfield.example");
const LESLIE: (&str, &str) = ("Leslie Grant", "leslie@grant.example");
const PETER: (&str, &str) = ("Peter Novak", "peter@novak.example");
const MEI: (&str, &str) = ("林梅", "mei@northlane.example");
const JONAS: (&str, &str) = ("Jonas Weber", "jonas@weber-druck.example");
const AMARA: (&str, &str) = ("Amara Okafor", "amara@signsandplaces.example");
const YANG: (&str, &str) = ("周扬", "zhouyang@hutong.example");
const AUNT: (&str, &str) = ("小姨", "xiaoyi@family.example");
const CHEN: (&str, &str) = ("陈师傅", "chen@fangdong.example");
const PEOPLE: [(&str, &str); 9] = [TOM, LESLIE, PETER, MEI, JONAS, AMARA, YANG, AUNT, CHEN];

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
            _ => (letter.to[0].1, if letter.done { Role::Archive } else { Role::Inbox }),
        };
        let account = self.store.account(account)?.id;
        let letter = store::Letter { seen: letter.read, old: !letter.stranger, ..store::Letter::new(role, &mail) };
        Ok(self.store.arrive(&account, &letter)?.thread_id)
    }

    /// A day from now, as a letter would call it.
    fn day(&self, days: i64, format: &str) -> String {
        let at = Timestamp::from_millisecond(self.now + days * DAY).unwrap_or_default();
        at.to_zoned_datetime(TimeZone::system()).strftime(format).to_string()
    }

    fn act(&mut self, actor: &Actor, change: Change, threads: &[&str], reason: Option<&str>) -> Result<()> {
        let threads = threads.iter().map(|id| (*id).into()).collect();
        let reason = reason.map(str::to_owned);
        self.store.order::<Outcome>(actor, Command::Act { change, threads, reason }).map(drop)
    }

    fn people(&mut self) -> Result<()> {
        // Tom, who has been asking Li Hua things since the exam.
        self.put(Letter::new("tom-1", ("Li Hua", HOME), TOM.1, "Come to Beijing", 9 * DAY,
            "Dear Tom,\n\nHow time flies! It has been twelve years since the letter in which I recommended you three ways to learn \
             Chinese well, and you have used none of them.\n\nCome and practise. The magnolias open in the middle of March, the \
             sofa folds out, and there is a cat downstairs who does not trust anybody yet.\n\nYours,\nLi Hua"))?;
        self.put(Letter { re: &["tom-1"], read: true, ..Letter::new("tom-2", TOM, HOME, "Re: Come to Beijing", 4 * DAY,
            "Dear Li Hua,\n\nYour letter made my week. I read it to my mother, who asked whether you are still “so polite”.\n\nI am \
             looking at flights. Is a week too long for your sofa?\n\nTom") })?;
        let tom = self.put(Letter { re: &["tom-1", "tom-2"], ..Letter::new("tom-3", TOM, HOME, "Re: Come to Beijing", 12 * MINUTE,
            "Dear Li Hua,\n\nIt is done: I land on **14 March at 10:25**, Terminal 3, and fly home on the 22nd. Three questions before \
             I start packing:\n\n1. Your sofa, or should I take a room near the Drum Tower for a few nights? I snore. My mother says \
             I must tell you.\n2. What do I bring your parents? Last time you said “nothing”, and I have since learned that “nothing” \
             is never the answer.\n3. The Great Wall: which part would *you* go to?\n\nI still have your letter about the Dragon Boat \
             Festival on my fridge.\n\nYours,\nTom") })?;

        // Work.
        let friday = self.day(2, "%A");
        let mei = self.put(Letter {
            pictures: &[("signs", SIGNS)],
            files: &[("Harbour signs, both options.pdf", SIGNS_PDF)],
            ..Letter::new("mei-1", MEI, WORK, "Harbour Museum signs: A or B?", 48 * MINUTE, &format!(
                "<p>Hua,</p><p>Both options are drawn up to scale:</p><p><img src=\"cid:signs\" alt=\"The two signs side by side\"></p>\
                 <ul><li><b>A</b> keeps the museum’s blue and fits both directions on one board.</li>\
                 <li><b>B</b> can be read from the ferry. I stood on the pier with a paper one and it works, even in rain.</li></ul>\
                 <p>I lean towards B. The printer needs our answer by <b>{friday} noon</b>, otherwise we lose the slot until after \
                 New Year.</p><p>林梅</p>"
            ))
        })?;
        let amara = self.put(Letter::new("amara-1", AMARA, WORK, "Would you speak in Lisbon in May?", 3 * HOUR, &format!(
            "Dear Hua,\n\nI run *Signs & Places*, a small conference about how people find their way. Tom Whitfield showed me the \
             hospital you did in Suzhou, the one where nobody asks for directions any more, and I would love you to tell that \
             story.\n\n- **21 May**, Lisbon, 25 minutes plus questions\n- About 200 people: designers, architects, two very \
             opinionated bus drivers\n- We pay for travel, three nights and a fee\n\nIf you are interested, I need a title and two \
             sentences by **{}**.\n\nWarmly,\nAmara Okafor", self.day(15, "%-d %B"))))?;
        self.put(Letter::new("jonas-1", ("Li Hua", WORK), JONAS.1, "Invoice 118", 6 * DAY,
            "Dear Jonas,\n\nHere is the invoice for the ferry timetable boards. Thank you for getting them printed so quickly.\n\nLi Hua"))?;
        let jonas = self.put(Letter { re: &["jonas-1"], ..Letter::new("jonas-2", JONAS, WORK, "Re: Invoice 118", 21 * HOUR,
            "Hello Hua,\n\nour accounting cannot book it, because two things are missing: our VAT number (DE 118 204 773) and the \
             order number (WD-2291). Could you send it once more with both? Then it goes out with this week’s payments.\n\nBest \
             regards\nJonas Weber") })?;

        // A few people talking.
        let all_but = |writer| -> Vec<_> {
            [("Li Hua", HOME), TOM, LESLIE, PETER].into_iter().filter(|one| *one != writer).collect()
        };
        self.put(Letter { to: all_but(LESLIE), read: true, ..Letter::new("club-1", LESLIE, HOME, "Reading group: what next?", 3 * DAY,
            "We finished *The Pillow Book* and I refuse to go another month without homework. Suggestions?\n\nLeslie") })?;
        self.put(Letter {
            re: &["club-1"],
            to: all_but(PETER),
            read: true,
            ..Letter::new(
                "club-2",
                PETER,
                HOME,
                "Re: Reading group: what next?",
                3 * DAY - 2 * HOUR,
                "Something short, please. I read on the tram and the tram got faster.\n\nPeter",
            )
        })?;
        self.put(Letter {
            re: &["club-1", "club-2"],
            to: all_but(("Li Hua", HOME)),
            ..Letter::new(
                "club-3",
                ("Li Hua", HOME),
                HOME,
                "Re: Reading group: what next?",
                2 * DAY,
                "Lu Xun’s short stories? Three pages each, and you will argue about them for a week.\n\nLi Hua",
            )
        })?;
        self.put(Letter { re: &["club-1", "club-2", "club-3"], to: all_but(LESLIE), ..Letter::new("club-4", LESLIE, HOME,
            "Re: Reading group: what next?", 26 * HOUR,
            "Lu Xun it is. First Sunday of January, my kitchen, seven o’clock. Peter brings the dumplings he keeps talking about.\n\n\
             Leslie") })?;

        // Home.
        self.put(Letter { pictures: &[("cat", CAT)], ..Letter::new("cat-1", YANG, HOME, "楼下那只狸花猫", 2 * HOUR,
            "<p>它今天终于肯让我摸了，就一下，然后瞪了我五分钟。</p><p><img src=\"cid:cat\" alt=\"墙头上的狸花猫\"></p>\
             <p>物业说开春要给院里的猫登记，得有个名字。我投“李华”一票：写信那么客气，瞪人也那么客气。</p><p>周扬</p>") })?;
        self.put(Letter { read: true, ..Letter::new("aunt-1", AUNT, HOME, "过年几号回来", 25 * HOUR,
            "你妈说你又没订票。二十八之前回来，帮我贴春联，去年你姨夫把“福”贴正了。\n\n饺子馅我定了：韭菜鸡蛋一半，白菜猪肉一半，别再跟我争。\n\n小姨") })?;
        self.put(Letter::new("table-1", LESLIE, HOME, "Table manners (urgent)", 5 * HOUR,
            "Li Hua, help.\n\nI am having dinner at a Chinese friend’s parents’ on Saturday, and I remember that you once wrote me \
             **a whole letter** about this. Something about chopsticks and rice, and who sits down first? I have turned the house \
             upside down and I cannot find it.\n\nDo you still have it?\n\nLeslie"))?;

        // Later.
        let lease = self.put(Letter { read: true, ..Letter::new("lease-1", CHEN, HOME, "302 续租", 5 * DAY,
            "小李，房子二月底到期，房租不涨，想续的话一月中旬前告诉我就行，合同我带过去。暖气片还漏水吗？漏我顺便带师傅来。\n\n陈师傅") })?;
        let photos = self.put(Letter { read: true, ..Letter::new("photos-1", PETER, HOME, "The photos from Chengdu", 6 * DAY,
            "All 214 of them, once my brother gives me the disk back. Remind me if you do not hear from me.\n\nPeter") })?;
        let morning = when::parse(&self.day(11, "%Y-%m-%d 9:00"), self.now, &TimeZone::system())?;
        self.act(&Actor::User, Change::Later { until: Some(morning) }, &[&lease], None)?;
        self.act(&Actor::User, Change::Later { until: None }, &[&photos], None)?;
        self.act(&Actor::User, Change::Pin, &[&mei], None)?;

        // What an agent made of the morning's mail.
        let claude = Actor::Agent("claude-code".into());
        let (zh, by) = (self.zh, self.day(15, if self.zh { "%-m 月 %-d 日" } else { "%-d %B" }));
        let noon = self.day(2, "%A");
        let notes = [
            (
                &tom,
                String::from(if zh {
                    "三个问题，回信草稿写好了，等你看"
                } else {
                    "Three questions. A draft answer is waiting for you"
                }),
            ),
            (
                &mei,
                if zh {
                    "要你在后天中午前选 A 或 B，林梅倾向 B".into()
                } else {
                    format!("Needs A or B from you by {noon} noon. Mei leans towards B")
                },
            ),
            (
                &amara,
                if zh {
                    format!("{by}前要一个题目和两句话")
                } else {
                    format!("Wants a title and two sentences by {by}")
                },
            ),
            (
                &jonas,
                String::from(if zh {
                    "发票少了税号和订单号，改好的回信在等你"
                } else {
                    "Two numbers missing on the invoice. The reply is ready"
                }),
            ),
        ];
        let reason = if zh { "早上过一遍收件箱" } else { "Going through the inbox this morning" };
        for (thread, note) in notes {
            self.act(&claude, Change::Note { text: note }, &[thread], Some(reason))?;
        }
        Ok(())
    }

    fn machines(&mut self) -> Result<()> {
        self.put(Letter::new("code-1", ("Parcel Post", "noreply@parcelpost.example"), HOME, "Your sign-in code", 2 * MINUTE,
            "Someone, most likely you, is signing in to Parcel Post.\n\nYour verification code is\n\n**482 913**\n\nIt works for ten minutes. \
             We will never ask you for it."))?;
        self.put(Letter { list: Some("out@parcelpost.example"), ..Letter::new("parcel-1", ("Parcel Post", "delivery@parcelpost.example"), HOME,
            "Out for delivery today", 90 * MINUTE,
            "A parcel from **Weber Druck** is on the van and should reach you between 14:00 and 17:00.\n\nNobody home? It goes to the \
             bakery downstairs.") })?;
        let travel = self.day(9, "%A, %-d %B");
        self.put(Letter::new("train-1", ("Rail Tickets", "booking@railtickets.example"), HOME, "Booked: Beijing South to Hangzhou East", 4 * HOUR, &format!(
            "<table width=\"100%\" bgcolor=\"#f4f1ec\" cellpadding=\"0\" cellspacing=\"0\"><tr><td align=\"center\" style=\"padding:28px 12px\">\
             <table width=\"520\" cellpadding=\"0\" cellspacing=\"0\" style=\"background:#ffffff;border-radius:10px;font-family:-apple-system,Helvetica,Arial,sans-serif;color:#23211d\">\
             <tr><td style=\"padding:26px 32px 6px;font-size:13px;color:#8a8478\">Booking RT-4471-K</td></tr>\
             <tr><td style=\"padding:0 32px 18px;font-size:22px;font-weight:600\">{travel}</td></tr>\
             <tr><td style=\"padding:0 32px\"><table width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" style=\"border-top:1px solid #ece8e1;border-bottom:1px solid #ece8e1\"><tr>\
             <td style=\"padding:20px 0\"><div style=\"font-size:28px;font-weight:600\">09:00</div><div style=\"color:#6b665d\">Beijing South</div></td>\
             <td align=\"center\" style=\"color:#a39d92;font-size:13px\">G35<br>4 h 28 min</td>\
             <td align=\"right\" style=\"padding:20px 0\"><div style=\"font-size:28px;font-weight:600\">13:28</div><div style=\"color:#6b665d\">Hangzhou East</div></td></tr></table></td></tr>\
             <tr><td style=\"padding:18px 32px 28px;line-height:1.6;color:#6b665d\">Carriage 6, seat 12F, by the window.<br>Bring the ID you booked with. The gate closes two minutes before departure.</td></tr>\
             </table></td></tr></table>")))?;
        self.put(Letter { list: Some("out@forge.example"), ..Letter::new("forge-1", ("Nils Berg", "notifications@forge.example"), SIDE,
            "[paperboat] Fix the crash when a list is empty (#214)", 6 * HOUR,
            "Nils Berg wants to merge 2 commits into `main`.\n\nFixes #209. The row height was read before there was a row. I added a test \
             that fails without the change.\n\n[View it on Forge](https://forge.example/paperboat/pull/214)") })?;
        self.put(Letter { list: Some("out@forge.example"), ..Letter::new("forge-2", ("Forge", "notifications@forge.example"), SIDE,
            "[paperboat] All checks passed on main", 7 * HOUR,
            "`test`, `lint` and `package` passed in 3 min 12 s.\n\n[See the run](https://forge.example/paperboat/runs/881)") })?;
        self.put(Letter { list: Some("out@sundaymargin.example"), pictures: &[("letters", LETTERS)], ..Letter::new("margin-1",
            ("The Sunday Margin", "ada@sundaymargin.example"), HOME, "Nobody writes letters any more (they do)", 9 * HOUR,
            "<table width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" style=\"background:#fbf8f2\"><tr><td align=\"center\" style=\"padding:32px 16px\">\
             <table width=\"560\" cellpadding=\"0\" cellspacing=\"0\"><tr><td>\
             <p style=\"font:600 13px/1.4 -apple-system,sans-serif;color:#b5552f;margin:0 0 10px\">The Sunday Margin, no. 86</p>\
             <h1 style=\"font:500 34px/1.2 Georgia,'New York',serif;color:#23211d;margin:0 0 20px\">Nobody writes letters any more (they do)</h1>\
             <img src=\"cid:letters\" width=\"560\" alt=\"Two envelopes over green hills\" style=\"border-radius:8px;display:block\">\
             <p style=\"font:18px/1.65 Georgia,'New York',serif;color:#3a362f;margin:24px 0 16px\">The post office in my street closed in the spring. \
             In the autumn a red box appeared on the wall where it had been, put up by the woman who runs the shoe repair next door. She empties it \
             herself at five. “People kept coming with envelopes,” she told me, “and they looked so lost.”</p>\
             <p style=\"font:18px/1.65 Georgia,'New York',serif;color:#3a362f;margin:0 0 16px\">I counted this week: eleven letters, two postcards and, \
             for reasons nobody can explain, a single glove. What makes a letter a letter is that somebody sat down for it. You can feel it in the \
             second sentence, where they stop saying hello and start telling you something.</p>\
             <p style=\"font:18px/1.65 Georgia,'New York',serif;color:#3a362f;margin:0\">So here is this week’s homework. Write to one person who \
             does not expect it. Do not say you hope they are well. Tell them about the glove.</p>\
             <p style=\"font:14px/1.6 -apple-system,sans-serif;color:#8a8478;margin:32px 0 0\">You get this because you signed up at a reading in 2024. \
             <a href=\"https://sundaymargin.example/unsubscribe\" style=\"color:#8a8478\">Unsubscribe</a></p>\
             </td></tr></table></td></tr></table>") })?;
        self.put(Letter::new("bakery-1", ("Corner Bakery", "receipts@cornerbakery.example"), HOME, "Your receipt: ¥64.00", 23 * HOUR,
            "<p>Thank you, Li Hua.</p><table border=\"1\"><tr><th>Item</th><th>Price</th></tr><tr><td>2 sesame flatbread</td><td>¥24.00</td></tr>\
             <tr><td>1 walnut loaf</td><td>¥40.00</td></tr><tr><td>Total</td><td>¥64.00</td></tr></table><p>Paid by card ending in 0417.</p>"))?;
        self.put(Letter::new("bank-1", ("Harbour Bank", "statements-noreply@harbourbank.example"), HOME, "Your December statement is ready", 28 * HOUR,
            "Your statement for December is in the app under Documents.\n\nWe do not attach it, because mail can be read on the way."))?;
        self.put(Letter { list: Some("out@smalltools.example"), ..Letter::new("tools-1", ("Small Tools", "weekly@smalltools.example"), SIDE,
            "Small Tools 112: programs that do one thing", 2 * DAY,
            "- **tally** counts things in a text file and stops there\n- **fold** folds long lines, properly this time\n- **moss** turns a folder \
             of notes into a site, slowly and on purpose\n\nTwo of the three were written by one person in one weekend. That is the whole newsletter.") })?;
        Ok(())
    }

    fn strangers(&mut self) -> Result<()> {
        self.put(Letter { stranger: true, ..Letter::new("yuki-1", ("Yuki Tanaka", "yuki@tanaka.example"), HOME, "Are you the Li Hua?", 70 * MINUTE,
            "Hello,\n\nI teach English in Osaka. My students are convinced that the Li Hua in their textbook is a real person who never gets \
             an answer, and they would like to write one.\n\nIf you are that Li Hua, may I send you twenty-six letters?\n\nYuki Tanaka") })?;
        self.put(Letter { stranger: true, ..Letter::new("rex-1", ("Rex Calloway", "rex@pipelinepros.example"), WORK, "Quick question, Hua", 5 * HOUR,
            "Hi Hua,\n\nLoved what Northlane is doing in the signage space! We help studios like yours book 30+ qualified meetings a month.\n\n\
             Worth a quick 15 minutes on Tuesday?\n\nRex\nPipeline Pros") })?;
        self.put(Letter {
            stranger: true,
            list: Some("out@dailygrowth.example"),
            ..Letter::new(
                "growth-1",
                ("Daily Growth", "team@dailygrowth.example"),
                SIDE,
                "You’re in! Your first 10 growth hacks",
                8 * HOUR,
                "Welcome aboard! Every day at 6 a.m. we will send you one growth hack that nobody asked for.",
            )
        })?;
        Ok(())
    }

    /// Everything that is finished, so there is something to look back at.
    fn done(&mut self) -> Result<()> {
        // Its id, who wrote it, the account, the subject, how many days ago, and the text.
        type Old<'a> = (&'a str, (&'a str, &'a str), &'a str, &'a str, i64, &'a str);
        let old: &[Old] = &[
            (
                "old-mei-1",
                MEI,
                WORK,
                "Ferry timetable boards are up",
                7,
                "They went up this morning. An old man read the whole board, nodded and caught his ferry. I think that is the best review we have ever had.",
            ),
            (
                "old-amy-1",
                ("Amy Clarke", "amy@clarke.example"),
                HOME,
                "Thank you for the tea",
                8,
                "It arrived in one piece and the whole office smells of it. My turn next.",
            ),
            (
                "old-print-1",
                JONAS,
                WORK,
                "Proofs for the timetable boards",
                10,
                "Proofs attached to the parcel. Please check the blue on board 4 in daylight.\n\nJonas",
            ),
            (
                "old-gym-1",
                ("Lakeside Pool", "booking@lakesidepool.example"),
                HOME,
                "Your lane is booked: Tuesday 7:00",
                11,
                "Lane 3, Tuesday, 7:00 to 7:45.",
            ),
            ("old-yang-1", YANG, HOME, "周六羽毛球", 12, "还是老地方，下午三点。这次你带球，上次那筒是我买的。"),
            (
                "old-forge-1",
                ("Forge", "notifications@forge.example"),
                SIDE,
                "[paperboat] Release 2.4.0 is out",
                13,
                "Published by you. 14 downloads in the first hour.",
            ),
            (
                "old-lib-1",
                ("City Library", "noreply@citylibrary.example"),
                HOME,
                "Two books are due back on Friday",
                14,
                "*The Pillow Book* and *A Field Guide to Roofs*. You can renew each of them once.",
            ),
            ("old-aunt-1", AUNT, HOME, "给你寄了点东西", 15, "两瓶辣椒酱，一包核桃。辣椒酱放冰箱，核桃别放冰箱。"),
            (
                "old-peter-1",
                PETER,
                HOME,
                "Tram number 11",
                17,
                "They have painted it yellow. I thought you should know before you read it in the news.",
            ),
            (
                "old-hotel-1",
                ("Hotel Miramar", "reservations@hotelmiramar.example"),
                WORK,
                "Your stay in Porto",
                19,
                "Two nights, breakfast included. The front door closes at midnight, but the back door does not.",
            ),
            (
                "old-tom-1",
                TOM,
                HOME,
                "The Tang poem",
                21,
                "I learned it by heart, as you recommended. My neighbour thought I was on the phone.",
            ),
            (
                "old-mei-2",
                MEI,
                WORK,
                "Notes from the museum visit",
                22,
                "Three things we did not know:\n\n1. The main entrance is not the one people use.\n2. Everybody asks the man at the cloakroom.\n3. He is retiring in spring.",
            ),
            (
                "old-shop-1",
                ("Paper & Ink", "orders@paperandink.example"),
                HOME,
                "Order 5512 is on its way",
                24,
                "One box of envelopes, cream, 100 pieces.",
            ),
            (
                "old-leslie-1",
                LESLIE,
                HOME,
                "Your recipe for tomato and egg",
                26,
                "It worked. It worked so well that my flatmate now introduces it as hers.",
            ),
            (
                "old-rail-1",
                ("Rail Tickets", "booking@railtickets.example"),
                WORK,
                "Booked: Hangzhou East to Suzhou",
                27,
                "G7520, carriage 3, seat 4A.",
            ),
            (
                "old-amy-2",
                ("Amy Clarke", "amy@clarke.example"),
                HOME,
                "A question about chopsticks",
                30,
                "My son wants to know whether left-handed people sit at the corner of the table on purpose.",
            ),
            (
                "old-tools-1",
                ("Small Tools", "weekly@smalltools.example"),
                SIDE,
                "Small Tools 109: clocks",
                33,
                "Four clocks for the terminal, one of them wrong on purpose.",
            ),
            ("old-landlord", CHEN, HOME, "水表", 36, "明天上午有人来抄水表，家里没人的话把数字拍给我。"),
            ("old-yang-2", YANG, HOME, "那家面馆关了", 41, "门口贴了张纸：“回老家了，谢谢各位。”下次得换地方了。"),
            (
                "old-peter-2",
                PETER,
                HOME,
                "Happy birthday from the tram",
                48,
                "The whole carriage signed a card. I will bring it when I come.",
            ),
        ];
        for (id, from, to, subject, days, body) in old {
            // Not all at the same time of day.
            let ago = days * DAY + (days * 7919 % 600) * MINUTE;
            self.put(Letter { read: true, done: true, ..Letter::new(id, *from, to, subject, ago, body) })?;
        }
        Ok(())
    }

    /// What two agents did today, and what they are waiting for.
    fn agents(&mut self) -> Result<()> {
        let zh = self.zh;
        for name in ["claude-code", "codex"] {
            self.store.order::<()>(&Actor::Agent(name.into()), Command::Meet)?;
        }
        self.store.order::<()>(&Actor::User, Command::AgentLevel { name: "codex".into(), level: Level::Draft })?;

        let claude = Actor::Agent("claude-code".into());
        let codex = Actor::Agent("codex".into());
        let mut tidied = vec![];
        for (i, (name, address, subject, body)) in [
            (
                "Parcel Post",
                "delivery@parcelpost.example",
                "Delivered: your parcel from Paper & Ink",
                "Left with the bakery downstairs at 15:42.",
            ),
            (
                "Harbour Bank",
                "statements-noreply@harbourbank.example",
                "Card payment: ¥64.00",
                "Corner Bakery, card ending in 0417.",
            ),
            (
                "Forge",
                "notifications@forge.example",
                "[paperboat] All checks passed on fix-empty-list",
                "`test`, `lint` and `package` passed in 3 min 5 s.",
            ),
            (
                "Lakeside Pool",
                "booking@lakesidepool.example",
                "Your lane is booked: Tuesday 7:00",
                "Lane 5, Tuesday, 7:00 to 7:45.",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let to = if address.ends_with("forge.example") { SIDE } else { HOME };
            tidied.push(self.put(Letter::new(
                &format!("tidy-{i}"),
                (name, address),
                to,
                subject,
                (30 + 7 * i as i64) * HOUR,
                body,
            ))?);
        }
        let ids: Vec<&str> = tidied.iter().map(String::as_str).collect();
        self.act(
            &claude,
            Change::Done,
            &ids,
            Some(if zh {
                "已送达、已付款、已通过的通知"
            } else {
                "Notices about things that are already over"
            }),
        )?;

        self.answer(
            &claude,
            "tom-3",
            "Dear Tom,\n\nThe sofa, of course. The cat downstairs snores too, and nobody has complained.\n\nFor my parents: tea is safe, \
             anything from your mother’s kitchen is better. Say it is from her.\n\nFor the Wall I would go to Jinshanling, on a weekday, \
             early. It is two hours away and worth every minute.\n\nI will be at Terminal 3, holding a sign with your name spelled \
             correctly this time.\n\nYours,\nLi Hua",
            if zh { "你让我把能答的都先答好" } else { "You asked me to answer what I can" },
        )?;
        self.answer(
            &codex,
            "jonas-2",
            "Dear Jonas,\n\nHere it is again with both numbers on it: VAT DE 118 204 773 and order WD-2291. Sorry for the extra round.\n\nLi Hua",
            if zh { "赶得上他们这周的付款" } else { "In time for this week’s payments" },
        )?;
        if zh {
            self.answer(
                &claude,
                "aunt-1",
                "小姨，\n\n票订好了，早上九点的车，下午一点半到。春联我来贴，福字也给我留着。\n\n年糕要多做一点，去年没吃够。\n\n华",
                "车次时间来自订票确认信",
            )?;
        }

        // The user was halfway through a letter of their own.
        let account = self.store.account(HOME)?.id;
        let write = Write {
            account_id: account,
            kind: DraftKind::New,
            message_id: None,
            from: HOME.into(),
            to: vec![Person::new("Amy Clarke", "amy@clarke.example")],
            cc: vec![],
            bcc: vec![],
            subject: "Left-handed at the table".into(),
            body: "Dear Amy,\n\nTell your son he is right, and that ".into(),
            files: vec![],
        };
        self.store.order::<Draft>(&Actor::User, Command::Write { over: None, write })?;

        // None of this happened in the last second, and what the user did to
        // set the scene is nobody's business.
        let db = &self.store.db;
        db.execute("DELETE FROM activity WHERE agent IS NULL", [])?;
        db.execute(
            "UPDATE activity SET at = ?1 - ?2 * (3 + (SELECT max(row) FROM activity) - row)",
            [self.now, MINUTE],
        )?;
        db.execute("UPDATE activity SET at = at - ?1 WHERE verb IN ('note', 'done')", [2 * HOUR])?;
        Ok(())
    }

    /// A reply an agent wrote, which waits for the user's word.
    fn answer(&mut self, agent: &Actor, id: &str, body: &str, reason: &str) -> Result<()> {
        let message = self.message(id)?;
        let write = Write { body: body.into(), ..self.store.reply(&message, false)? };
        let draft = self.store.order::<Draft>(agent, Command::Write { over: None, write })?.version;
        let send = Command::Send { draft, at: None, reason: Some(reason.into()) };
        self.store.order::<Sending>(agent, send).map(drop)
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
        store::{Filter, View},
    };

    #[test]
    fn the_sample_shows_every_part_of_the_app() {
        for zh in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let mut store = Store::open(dir.path()).unwrap();
            fill(&mut store, zh).unwrap();
            let list =
                |view, machines| store.threads(&Filter { view, machines, limit: 100, ..Filter::default() }).unwrap();
            let counts = store.counts(None).unwrap();
            assert_eq!((counts.later, counts.screener, counts.drafts), (2, 3, 1));
            assert_eq!(counts.waiting, if zh { 3 } else { 2 });
            assert_eq!((list(View::Inbox, Some(false)).len(), list(View::Inbox, Some(true)).len()), (8, 9));
            assert_eq!(list(View::Done, None).len(), 24);
            let machines = list(View::Inbox, Some(true));
            assert_eq!((machines[0].kind, machines[0].code.as_deref()), (Kind::Code, Some("482913")));
            assert!(store.activity(true, 50).unwrap().iter().all(|a| a.at < crate::now()));
            assert!(fill(&mut store, zh).is_err());
        }
    }
}
