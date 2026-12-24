// Signing in: where the mail is to be kept, what the window asks for, and what
// comes of it.
import { computed, signal } from "nsh";
import { t } from "nsh/i18n";
import { toast } from "../ui/Toast";
import { accounts, following, mailbox, settled } from "./mail";
import { type Account, engine, type Lihua, type Mailbox, type Provider, type Server } from "./native";
import { signingIn } from "./windows";

/** What the window asks for: where the mail is to be kept, a mailbox, or a code from another device. */
export type Page = "place" | "account" | "code";
/** Where the mail is kept: on the server that we run, on one that the user runs, or on this computer alone. */
export type Place = "official" | "own" | "here";

/** The address of the server that we run. It is not up yet, and until it has one nobody can choose it. */
export const official = null as string | null;

const blank = (email: string): Server => ({
  username: email,
  imap: { host: "", port: 993, security: "tls" },
  smtp: { host: "", port: 465, security: "tls" },
  keepsSent: false,
});

/** Everything the window shows, for a new account or for one whose password was refused. */
export function signInForm(account: Account | null) {
  /** Nobody has mail here yet, so where it is to be kept is still open. */
  const first = !account && mailbox() !== "own";
  const page = signal<Page>(first ? "place" : "account");
  const place = signal<Place>(official ? "official" : "here");
  /** The address of their own server as the user typed it, or the link that another device gave them. */
  const typed = signal("");
  /** The server that the user comes to with their mailbox. Without one, it is added to what is here. */
  const keeper = signal<Lihua | null>(null);
  const invitation = signal("");
  const code = signal("");

  const email = signal(account?.email ?? "");
  const name = signal(account?.name ?? "");
  const password = signal("");
  /** What was found out about an address whose service is not known by its name. */
  const found = signal<{ email: string; provider: Provider | null } | null>(null);
  /** The mail server as the user set it; before that the provider's own. */
  const chosen = signal<Server | null>(account?.server ?? null);
  const serverOpen = signal(false);

  const doing = signal<"asking" | "linking" | "looking" | "checking" | null>(null);
  /** The user is done with a page and waits for what comes of it. */
  const working = signal(false);
  const error = signal<string | null>(null);

  async function attempt(work: () => Promise<void>) {
    if (working()) return;
    working.set(true);
    error.set(null);
    try {
      await work();
    } catch (e) {
      error.set((e as Error).message);
    } finally {
      doing.set(null);
      working.set(false);
    }
  }

  const now = account ? null : following();
  if (now?.trouble?.kind === "signedOut") {
    // The server has forgotten this computer, which has to come to it again.
    keeper.set({ server: now.server, open: true });
    void engine.about(now.server).then(keeper.set, () => {});
  }

  function show(next: Page) {
    error.set(null);
    page.set(next);
  }
  const before = (): Page | null =>
    page() === "code" ? "account" : page() === "account" && first ? "place" : null;

  function done({ mailbox }: Mailbox) {
    settled(mailbox);
    signingIn.set(null);
  }

  /** Goes on from where the mail is to be kept. A link from another device has the code in it. */
  const goOn = () =>
    attempt(async () => {
      if (place() === "here") {
        keeper.set(null);
        return show("account");
      }
      const [server, code] = (place() === "official" ? official! : typed().trim()).split("#");
      if (!server) return;
      doing.set(code ? "linking" : "asking");
      if (code) return done(await engine.join(server, code));
      keeper.set(await engine.about(server));
      show("account");
    });

  /** Links this computer with the code from another one. */
  const link = () =>
    attempt(async () => {
      doing.set("linking");
      done(await engine.join(keeper()!.server, code()));
    });

  const address = () => email().trim();
  const complete = () => /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(address());
  const provider = computed(
    () => engine.provider(address()) ?? (found()?.email === address() ? found()!.provider : null),
  );
  const server = () => chosen() ?? provider()?.server ?? null;
  const ready = () => complete() && password() !== "" && !(provider() && !provider()!.server);

  const unknown = () => !account && complete() && !engine.provider(address()) && found()?.email !== address();
  let finding: Promise<void> | null = null;

  async function find(email: string) {
    doing.set("looking");
    const provider = await engine.findServer(email).catch(() => null);
    found.set({ email, provider });
    doing.set(null);
  }

  /** Finds out where the mail of an address is, once it is written out. */
  async function look() {
    while (unknown()) await (finding ??= find(address()).finally(() => (finding = null)));
  }

  const submit = () =>
    attempt(async () => {
      if (!ready()) return;
      const here = !account && !keeper() && accounts().some(({ email }) => email === address().toLowerCase());
      if (here) throw new Error(t("signin.here"));
      await look();
      if (ready()) await signIn();
    });

  async function signIn() {
    if (!server()) chosen.set(blank(address()));
    if (!server()!.imap.host || !server()!.smtp.host) {
      serverOpen.set(true);
      throw new Error(t("signin.noServer"));
    }
    doing.set("checking");
    const who = {
      id: account?.id ?? null,
      email: address(),
      name: name().trim(),
      // Google shows app passwords in groups of four; the spaces are not part of them.
      password: provider()?.passwordPage ? password().replace(/\s/g, "") : password(),
      server: server()!,
    };
    const to = keeper();
    done(await (to ? engine.enter(to.server, who, invitation().trim() || null) : engine.signIn(who)));
    toast(t("signin.done", { email: who.email }));
  }

  return {
    account,
    first,
    page,
    show,
    before,
    place,
    typed,
    keeper,
    invitation,
    code,
    goOn,
    link,
    email,
    name,
    password,
    provider,
    server,
    chosen,
    serverOpen,
    doing,
    working,
    error,
    ready,
    look,
    submit,
  };
}

export type SignInForm = ReturnType<typeof signInForm>;
