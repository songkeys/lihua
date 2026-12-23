// Signing in to a mail server: what the window asks for, and what comes of it.
import { computed, signal } from "nsh";
import { t } from "nsh/i18n";
import { toast } from "../ui/Toast";
import { settled } from "./mail";
import { type Account, engine, type Problem, type Provider, type Server } from "./native";
import { signingIn } from "./windows";

const blank = (email: string): Server => ({
  username: email,
  imap: { host: "", port: 993, security: "tls" },
  smtp: { host: "", port: 465, security: "tls" },
  keepsSent: false,
});

const said = (problem: Problem) =>
  problem.kind === "other"
    ? problem.text
    : t(`signin.problem.${problem.kind}`, { host: problem.host, said: problem.said ?? "" });

/** Everything the window shows, for a new account or for one whose password was refused. */
export function signInForm(account: Account | null) {
  const email = signal(account?.email ?? "");
  const name = signal(account?.name ?? "");
  const password = signal("");
  /** What was found out about an address whose service is not known by its name. */
  const found = signal<{ email: string; provider: Provider | null } | null>(null);
  /** The server as the user set it; before that the provider's own. */
  const chosen = signal<Server | null>(account?.server ?? null);
  const serverOpen = signal(false);
  const doing = signal<"looking" | "checking" | null>(null);
  /** The user is done with the form and waits for what comes of it. */
  const working = signal(false);
  const error = signal<string | null>(null);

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

  async function submit() {
    if (!ready() || working()) return;
    working.set(true);
    error.set(null);
    try {
      await look();
      if (ready()) await signIn();
    } catch (e) {
      error.set((e as Error).message);
    } finally {
      doing.set(null);
      working.set(false);
    }
  }

  async function signIn() {
    if (!server()) chosen.set(blank(address()));
    if (!server()!.imap.host || !server()!.smtp.host) {
      serverOpen.set(true);
      return error.set(t("signin.noServer"));
    }
    doing.set("checking");
    const { mailbox, problem } = await engine.signIn({
      id: account?.id ?? null,
      email: address(),
      name: name().trim(),
      // Google shows app passwords in groups of four; the spaces are not part of them.
      password: provider()?.passwordPage ? password().replace(/\s/g, "") : password(),
      server: server()!,
    });
    if (problem) return error.set(said(problem));
    settled(mailbox);
    signingIn.set(null);
    toast(t("signin.done", { email: address() }));
  }

  return {
    account,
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
