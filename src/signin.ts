// Signing in to a mailbox, and moving the mail to a server: what is asked on the sheet for it, and what comes of it.
import { batch, computed, type InputRef, linkedSignal, openUrl, reduceMotion, signal, type ViewRef } from "nsh";
import { t } from "nsh/i18n";
import { OAuth2 } from "nsh-oauth2";
import { complain, toast } from "../ui/Toast";
import { touch } from "../ui/touch";
import { small } from "./desk";
import { close, forget, onDesk, tidy } from "./letters";
import {
  accounts,
  closed,
  fly,
  following,
  go,
  greeting,
  leaving,
  mailbox,
  onHappened,
  page as open,
  settled,
} from "./mail";
import {
  type Account,
  engine,
  type Hosts,
  isMicrosoft,
  type Lihua,
  type Mailbox,
  type Moving,
  type Problem,
  type Provider,
  Refusal,
  type SignIn,
  type Who,
} from "./native";
import { chinese, hostOf, offline, spaced } from "./text";
import { closeSettings, openSettings, showMain } from "./windows";

/** What the sheet asks for: where mail is to be kept, a mailbox, a code from another device, or whether to move it all. */
type Page = "place" | "account" | "code" | "move";
/** Where the mail is kept: on the server that we run, on one that the user runs, or on this computer alone. */
export type Place = "official" | "own" | "here";

/** The address of the server that we run. */
const official = "https://lihua.app";
export const isOfficial = (server: string) => hostOf(server) === hostOf(official);

/** Where Microsoft sends whoever has signed in there on a phone. It knows this address, which leads back into the app. */
const APPROVED = "lihua://approved";

/** The services most people have, to finish an address with. */
const usual = {
  zh: ["qq.com", "163.com", "126.com", "gmail.com", "outlook.com", "icloud.com"],
  en: ["gmail.com", "outlook.com", "icloud.com", "yahoo.com"],
};

/** How long the password is that a service makes for one app, if its own pages say so. */
export const wholeOf = (provider: Provider | null) =>
  provider?.passwordPage && provider.words && !["qiye", "feishu", "lark"].includes(provider.words) ? 16 : null;
/** How many characters of one there are. Pages show it in groups, whose spaces and dashes do not count. */
export const lengthOf = (code: string) => code.replace(/[\s-]/g, "").length;

const blank: Hosts = {
  username: "",
  imap: { host: "", port: 993, security: "tls" },
  smtp: { host: "", port: 465, security: "tls" },
  keepsSent: false,
};

/** What the user of this computer is called, unless that is only a word to log in with. */
function called() {
  const name = engine.user();
  return /\S\s\S|[^ -~]/.test(name) ? name : "";
}

const pause = (time: number) => new Promise((resolve) => setTimeout(resolve, time));

/** What a mail service is called. */
export function serviceOf({ name, words }: Provider) {
  switch (words) {
    case "qq":
    case "exmail":
    case "netease":
    case "qiye":
    case "feishu":
    case "lark":
    case "alibaba":
      return t(`service.${words}`);
    default:
      return name;
  }
}

/** What a service calls the password that it wants from an app. */
export const codeOf = (provider: Provider | null) =>
  t(`code.${provider?.passwordPage ? (provider.words ?? "other") : "plain"}`);

/** Whether the server that has the mail of this computer has forgotten it, so that it has to come there again. */
const forgotten = () => following()?.trouble?.kind === "signedOut";

/** How far the mail is on its way to a server. */
export const moving = signal<Moving | null>(null);
onHappened((event) => event.type === "moving" && moving.set(event));

/** Everything the sheet shows, for a new account, for one whose password was refused, or for one that `moves` them all. */
function signInForm(account: Account | null, moves: boolean) {
  /** Whether there was mail of the user's own here when the sheet was begun. */
  const had = mailbox() === "own";
  /** Nobody has mail here yet, so where it is to be kept is still open. That is asked before anything else. */
  const first = () => !account && mailbox() !== "own";
  const again = account !== null || forgotten();
  /** Where the sheet begins. */
  const start: Page = moves || first() ? "place" : "account";
  const page = signal<Page>(start);
  const place = signal<Place>("official");
  /** The address of their own server as the user typed it, or the link that another device gave them. */
  const typed = signal("");
  /** The server that the user comes to with their mailbox. Without one, it is added to what is here. */
  const keeper = signal<Lihua | null>(null);
  /** Whether they have been there before, with this device or another. */
  const returning = signal(!account && again);
  const invitation = signal("");
  const code = signal("");
  /** Whether that came with a link, so that the user only has to say that it is from a device of theirs. */
  const given = signal(false);

  const email = signal(account?.email ?? "");
  const name = signal(account?.name ?? ((!first() && accounts()[0]?.name) || called()));
  const password = signal("");
  /** What was found out about a domain that is not known by its name. */
  const found = signal<{ domain: string; provider: Provider | null } | null>(null);
  /** Whether the user knows the servers of a service that was not found. */
  const byHand = signal(false);
  /** The mail server as the user set it; before that the service's own. */
  const chosen = signal(account?.server && "imap" in account.server ? account.server : null);
  const serverOpen = signal(false);
  /** The page at Microsoft that they sign in on, and what they have come back from there with, as long as it is good. */
  const visiting = signal("");
  const visited = signal<SignIn | null>(null);

  const doing = signal<"asking" | "linking" | "looking" | "browsing" | "checking" | "moving" | null>(null);
  /** The user is done with a page and waits for what comes of it. */
  const working = signal(false);
  /** What went wrong, in words for the user and the way it was told. */
  const error = signal<{ text: string; problem: Problem | null } | null>(null);
  /** It is done, and the stamp comes down on it. */
  const stamped = signal(false);
  /**
   * What the focus goes to: the address, the servers, the button for the page a password is made on, the password, the
   * name and the button that goes on. Where the mail is to be kept, it is the place that is chosen, or the address of
   * the server that is the user's own.
   */
  const at: {
    address?: InputRef;
    imap?: InputRef;
    smtp?: InputRef;
    opener?: ViewRef;
    password?: InputRef;
    name?: InputRef;
    go?: ViewRef;
    place?: ViewRef;
    server?: InputRef;
  } = {};

  if (returning()) {
    const { server } = following()!;
    keeper.set({ server, open: true });
    void engine.about(server).then(keeper.set, () => {});
  }

  const address = () => email().trim();
  /** Whether they want to be somebody new there, although somebody has this mailbox already. */
  const anew = linkedSignal(() => (keeper(), address(), chosen(), false));
  const domain = () => address().split("@")[1]?.toLowerCase() ?? "";
  const complete = () => /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(address());
  /** Whether the address says which service it is. Any other may know the user by another name, or have moved. */
  const sure = () => engine.provider(address()) !== null;
  const provider = () => engine.provider(address()) ?? (found()?.domain === domain() ? found()!.provider : null);
  const server = (): Hosts | null => {
    const its = provider()?.hosts ?? (lost() ? blank : null);
    return chosen() ?? (its && { ...its, username: address() });
  };
  /** Whether they sign in on a page at Microsoft, and have no password to give. */
  const atMicrosoft = () => (account ? isMicrosoft(account) : provider()?.hosts === null);
  /** Whether it was here before, so that there is nothing to add. */
  const here = () =>
    !account && !keeper() && !stamped() && accounts().some((one) => one.email === address().toLowerCase());
  /** Whether nobody knows where its mail is. */
  const lost = () => !account && found()?.domain === domain() && !found()!.provider;
  /** Whether the address is settled, so that the password comes next. */
  const known = () => account !== null || (!here() && (provider() !== null || (lost() && byHand())));
  const ready = () => {
    if (known()) return atMicrosoft() || password() !== "";
    return (complete() || endings().length === 1) && !here();
  };
  /** What the button says that goes on. */
  const go = () => {
    if (page() === "code") return t("signin.link");
    if (page() === "move") return t("signin.move");
    if (page() === "place" || !known()) return t("signin.continue");
    if (atMicrosoft() && !visited()) return t("signin.microsoft");
    return t(again || returning() ? "signin.go" : "signin.add");
  };

  /** What may be missing from the end of the address. */
  function endings() {
    const [who, domain = ""] = address().split("@");
    if (!who || account || provider()) return [];
    return usual[chinese() ? "zh" : "en"].filter((one) => one.startsWith(domain));
  }

  // Only for the words: its server is known.
  if (account && !sure()) {
    void engine.findServer(account.email).then(
      (provider) => found.set({ domain: domain(), provider }),
      () => {},
    );
  }

  /** Takes what is typed for the address. A Chinese keyboard has a full stop of its own. */
  const write = (text: string) =>
    batch(() => {
      const before = { address: address(), domain: domain() };
      error.set(null);
      email.set(text.replaceAll("。", "."));
      visited.set(null);
      if (domain() !== before.domain) {
        // What was filled in for one service is not for the next, least of all the password.
        chosen.set(null);
        byHand.set(false);
        password.set("");
      } else if (chosen()?.username === before.address) chosen.set({ ...chosen()!, username: address() });
    });

  /** The same for the password. What was wrong with the one before is said no longer. */
  const fill = (text: string) =>
    batch(() => {
      error.set(null);
      password.set(text);
    });

  const form = {
    account,
    moves,
    again,
    had,
    first,
    atStart,
    page,
    place,
    typed,
    keeper,
    returning,
    anew,
    invitation,
    code,
    given,
    email,
    domain,
    sure,
    write,
    fill,
    endings,
    end(domain: string) {
      write(`${address().split("@")[0]}@${domain}`);
      focus();
    },
    name,
    password,
    provider,
    server,
    atMicrosoft,
    visiting,
    chosen,
    serverOpen,
    byHand,
    setByHand() {
      byHand.set(true);
      focus();
    },
    here,
    lost,
    known,
    ready,
    go,
    doing,
    working,
    error,
    stamped,
    at,
    focus,
    show,
    back,
    comeBack,
    receive,
    begin,
    keep,
    link,
    move,
    submit,
  };

  /** Puts the focus on what is asked for next, once it is there. */
  function focus() {
    requestAnimationFrame(() => {
      // The other pages have a field that takes it.
      if (page() === "place" && place() !== "own") return at.place?.focus();
      // A phone has no keys that could press it, and would only draw a ring around it.
      if (page() === "code" && given()) return void (touch || at.go?.focus());
      if (page() !== "account") return;
      if (!known()) at.address?.focus();
      else if (atMicrosoft()) at.go?.focus();
      else if (!server()!.imap.host) at.imap?.focus();
      else if (!server()!.smtp.host) at.smtp?.focus();
      else if (provider()?.passwordPage && !password()) at.opener?.focus();
      else at.password?.focus();
    });
  }

  function show(next: Page) {
    batch(() => {
      error.set(null);
      given.set(false);
      // Whether they have been there before is asked together with where that is.
      if (next === "place") returning.set(false);
      page.set(next);
    });
    focus();
  }

  /** Whether there is nothing to go back to on the sheet. */
  function atStart() {
    return given() || page() === start;
  }

  /** Goes back one step on the sheet, and from where it began to where the user was. What is under way goes on. */
  function back() {
    // But nobody waits any longer for whoever is in their browser.
    if (doing() === "browsing") return void engine.leaveMicrosoft();
    if (working()) return;
    if (atStart()) return putAway();
    show(page() === "code" ? "account" : "place");
  }

  /** Takes the code that came with a link, and asks before it is used. */
  function receive(server: string, its: string) {
    if (working()) return;
    batch(() => {
      returning.set(true);
      place.set(isOfficial(server) ? "official" : "own");
      typed.set(server);
      keeper.set({ server, open: true });
      code.set(its.replace("-", ""));
      show("code");
      given.set(true);
    });
  }

  /** Has them be somebody new there with this mailbox. Whoever has said that they were there before gives a name first. */
  function begin() {
    const all = !returning();
    batch(() => {
      anew.set(true);
      returning.set(false);
      error.set(null);
    });
    if (moves) void move();
    else if (all) void submit();
    else requestAnimationFrame(() => at.name?.focus());
  }

  async function attempt(work: () => Promise<void>) {
    if (working()) return;
    working.set(true);
    error.set(null);
    try {
      await work();
    } catch (e) {
      const text = e instanceof Refusal ? why(e) : (e as Error).message;
      const problem = e instanceof Refusal ? e.problem : null;
      error.set({ text, problem });
      // What they came back with is good for nothing then.
      if (problem?.kind === "expired" || problem?.kind === "somebodyElse") visited.set(null);
      // Nobody sees that on a sheet that was put away meanwhile.
      if (signingIn() !== form) complain(text, { label: t("look"), run: () => lay(form) });
      else if (problem?.kind === "password") {
        // Whatever comes now takes its place.
        at.password?.focus();
        at.password?.setSelection(0, password().length);
      }
    } finally {
      doing.set(null);
      working.set(false);
    }
  }

  /** What most likely went wrong, and what to try. */
  function why({ problem, message }: Refusal) {
    if (page() === "move") {
      const host = hostOf(keeper()!.server);
      // It comes there with the first one.
      if (problem.kind === "shut" || problem.kind === "livesThere")
        return t(`signin.move.${problem.kind}`, { email: accounts()[0].email, host });
      const email = (problem.kind === "password" || problem.kind === "expired") && moving()?.account;
      if (!email) return message;
      const of = engine.provider(email);
      const service = of ? serviceOf(of) : (problem.host ?? "");
      return spaced(t("signin.move.refused", { service, email, host }));
    }
    // Where new people need an invitation, that is what whoever is not known hears.
    if (again && (problem.kind === "stranger" || problem.kind === "uninvited"))
      return t("signin.again.stranger", { host: problem.host ?? "" });
    /** Whether it is about our own server, and not about their mail service. */
    const ours = problem.host === hostOf(official);
    const of = ours ? null : provider();
    const service = of ? serviceOf(of) : (problem.host ?? "");
    /** Whether it is about a service whose servers are known, so that nothing is wrong with their names. */
    const known = ours || atMicrosoft() || [of?.hosts?.imap.host, of?.hosts?.smtp.host].includes(problem.host ?? "");
    /** What else they can do where a server does not get through. */
    const instead = first() && place() !== "here" ? t("signin.instead") : "";
    if (problem.kind === "offline" || (known && problem.kind === "unknown")) return t("signin.offline", { go: go() });
    if (known && offline(problem)) return spaced(t("signin.silent", { service, go: go() }) + instead);
    if (problem.kind === "private") return message + instead;
    // The user filled in what it is called themselves.
    if (problem.kind === "unknown" || problem.kind === "unreachable")
      return spaced(t(`signin.${problem.kind}`, { host: problem.host ?? "" }));
    if (problem.kind !== "password") return message;
    if (!of?.passwordPage) return spaced(t("signin.refused.plain", { service }));
    const all = wholeOf(of);
    if (all && lengthOf(password()) !== all)
      return spaced(t("signin.refused.length", { service, code: codeOf(of), all }));
    const refused = t("signin.refused", { service, code: codeOf(of) });
    const name = sure() ? "" : t("signin.refused.name", { service });
    return spaced(refused + name + (of.company ? t("signin.refused.company") : ""));
  }

  /** Shows the mail, and sends the sheet off to it once its stamp was seen. */
  async function done({ mailbox }: Mailbox) {
    unfinished = null;
    stamped.set(true);
    await pause(reduceMotion() ? 200 : 520);
    // The sheet goes to the mail, and not the letter it answers.
    greeting.set(false);
    settled(mailbox);
    if (signingIn() !== form) return;
    // Where it goes to is only there now.
    await pause(30);
    batch(() => {
      fly({ id: SHEET, to: "inbox" });
      signingIn.set(null);
    });
  }

  function keep() {
    return settle(false);
  }

  /** The same for those whose mail is there already, from another device. None of that is on this one alone. */
  function comeBack() {
    if (place() === "here") place.set("official");
    return settle(true);
  }

  /** Settles where the mail is kept, and asks for the mailbox next. */
  function settle(known: boolean) {
    return attempt(async () => {
      let there: Lihua | null = null;
      if (place() !== "here") {
        // A link from another device has the code in it.
        const [server, code] = (place() === "official" ? official : typed().trim()).split("/link#");
        if (!server) return at.server?.focus();
        doing.set(code && !moves ? "linking" : "asking");
        if (code && !moves) return done(await engine.join(server, code));
        there = await engine.about(server);
      }
      batch(() => {
        keeper.set(there);
        returning.set(known);
        show(moves ? "move" : "account");
      });
    });
  }

  /** Links this computer with the code from another one. */
  function link() {
    return attempt(async () => {
      doing.set("linking");
      await done(await engine.join(keeper()!.server, code()));
    });
  }

  /** Moves the mail of this computer to the server. What is being written goes along as a draft. */
  function move() {
    return attempt(async () => {
      const { server } = keeper()!;
      doing.set("moving");
      moving.set(null);
      closeSettings();
      tidy();
      forget();
      await done(await closed(engine.moveIn(server, invitation().trim() || null, anew() ? "new" : "anybody")));
      const another = { label: t("devices.another…"), run: () => openSettings("devices") };
      toast(t("signin.moved", { host: hostOf(server) }), another, 10_000);
    });
  }

  /** Finds out where the mail of an address is that nobody knows by its name. */
  async function look() {
    doing.set("looking");
    const provider = await engine.findServer(address());
    found.set({ domain: domain(), provider });
    if (provider) return;
    // Mostly it is the part after the @ that is wrong.
    at.address?.focus();
    at.address?.setSelection(email().indexOf("@") + 1, email().length);
  }

  /** Goes on from what is filled in: to what is missing, or into the mailbox. */
  function submit() {
    return attempt(async () => {
      if (!complete() && endings().length === 1) return form.end(endings()[0]);
      if (!complete() || here()) return;
      if (!known()) {
        await look();
        return known() ? focus() : undefined;
      }
      if (atMicrosoft()) {
        if (visited() || (await visit())) await enter(visited()!);
        return;
      }
      if (!password()) return focus();
      if (!server()!.imap.host || !server()!.smtp.host) {
        focus();
        throw new Error(t("signin.noServer"));
      }
      await enter({
        id: account?.id ?? null,
        email: address(),
        name: name().trim(),
        // Some show them in groups of four; the spaces are not part of them.
        password: provider()?.passwordPage ? password().replace(/\s/g, "") : password(),
        server: server()!,
      });
    });
  }

  /** Has the user sign in at Microsoft, and says whether there is something to go on with then. */
  async function visit() {
    const service = provider();
    const back = await (touch ? overTheApp() : inTheirBrowser());
    if (!back) return false;
    if (!account)
      batch(() => {
        // They may be somebody else there than they have said here.
        email.set(back.email);
        found.set({ domain: domain(), provider: service });
      });
    if (here()) return false;
    visited.set({ ...back, id: account?.id ?? null });
    return true;
  }

  async function inTheirBrowser() {
    doing.set("browsing");
    visiting.set(await engine.microsoftPage(address()));
    void openUrl(visiting());
    return engine.fromMicrosoft().finally(showMain);
  }

  /** A phone shows the page over the app until they are done with it, one way or another. */
  async function overTheApp() {
    doing.set("checking");
    const url = await engine.microsoftPage(address(), APPROVED);
    const link = await OAuth2.openAuthSession({ url, callbackScheme: "lihua" });
    return link ? engine.fromMicrosoft(link) : null;
  }

  async function enter(who: SignIn) {
    doing.set("checking");
    const to = keeper();
    const as: Who = anew() ? "new" : returning() ? "known" : "anybody";
    await done(await (to ? engine.enter(to.server, who, invitation().trim() || null, as) : engine.signIn(who)));
    if (again) toast(spaced(t("signin.done.again", { email: who.email })));
    else if (returning()) toast(t("signin.done.returning", { host: hostOf(to!.server) }));
    else toast(t("signin.done", { email: who.email }), { label: t("signin.another…"), run: () => signIn() }, 10_000);
  }

  return form;
}

export type SignInForm = ReturnType<typeof signInForm>;

/** The sheet that the user fills in now. */
export const signingIn = signal<SignInForm | null>(null);
/** One for a new account or for moving while it is put away: what is written on it stays there. */
let unfinished: SignInForm | null = null;

/** Asks for a new account, or again for one whose password was refused. */
export const signIn = (account: Account | null = null) => ask(account, false);
/** Asks whether to link this device, for which another one has given it a link. */
export function linkThis(link: string) {
  const [server, code] = URL.parse(link)?.href.split("/link#") ?? [];
  if (!server || !code) return;
  const to = following();
  if (to && !forgotten()) {
    const devices = { label: t("settings.devices"), run: () => openSettings("devices") };
    return complain(t("signin.given.linked", { host: hostOf(to.server) }), devices);
  }
  if (!to && mailbox() === "own") {
    const accounts = { label: t("settings.accounts"), run: () => openSettings("accounts") };
    return complain(t("signin.given.own"), accounts);
  }
  signIn();
  signingIn()!.receive(server, code);
}

/** Asks which server the mail of this computer is to move to. */
export const moveMail = () => ask(null, true);

function ask(account: Account | null, moves: boolean) {
  const now = signingIn();
  if (now?.account === account && now.moves === moves) return showMain();
  // A server that has forgotten this computer comes first, and its sheet is for nothing else. A code that somebody did
  // not want is not brought up again. And whoever has no mail here any more is asked anew where it is to be kept.
  const had = mailbox() === "own";
  if (unfinished?.again !== forgotten() || unfinished.moves !== moves || unfinished.had !== had || unfinished.given())
    unfinished = null;
  lay(account ? signInForm(account, false) : (unfinished ??= signInForm(null, moves)));
}

/** Lays a sheet on the desk, the way it was left. */
function lay(form: SignInForm) {
  const letter = onDesk();
  batch(() => {
    if (letter) close(letter);
    if (open() === "activity") go("inbox");
    signingIn.set(form);
    form.focus();
  });
  // On a phone it lies over the settings, and one comes back to them.
  if (!small()) showMain();
}

/** For how long the sheet goes back over the edge of the window, where it lies among the mail. */
export const AWAY = 280;
const going = signal(false);

/** Puts the sheet away, back to where it came from. */
export function putAway() {
  signingIn.set(null);
  if (!mailbox() || reduceMotion()) return;
  going.set(true);
  setTimeout(() => going.set(false), AWAY);
}

/** The same for good, with what is written on it. */
export function discard() {
  putAway();
  unfinished = null;
}

/** The sheet that is for that, as it leaves the desk. */
export const SHEET = "sign in";
/** What it says. It is still there while it leaves. */
export const sheet = computed<SignInForm | null>(
  (last = null) => signingIn() ?? (going() || leaving().some(({ id }) => id === SHEET) ? last : null),
);
/** The same as long as it answers the letter that greets, and lies beside that. Any other is by itself among the mail. */
export const answer = computed<SignInForm | null>((last = null) => (!mailbox() || sheet() === last ? sheet() : null));
