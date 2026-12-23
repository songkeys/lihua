// Signing in to a mail server: what the window asks for, and what comes of it.
import { computed, signal } from "nsh";
import { t } from "nsh/i18n";
import { toast } from "../ui/Toast";
import { settled } from "./mail";
import { type Account, engine, type Server } from "./native";
import { signingIn } from "./windows";

const blank = (email: string): Server => ({
  username: email,
  imap: { host: "", port: 993, security: "tls" },
  smtp: { host: "", port: 465, security: "tls" },
  keepsSent: false,
});

/** Everything the window shows, for a new account or for one whose password was refused. */
export function signInForm(account: Account | null) {
  const email = signal(account?.email ?? "");
  const name = signal(account?.name ?? "");
  const password = signal("");
  /** The server as the user set it, or as it was found; before that the provider's own. */
  const chosen = signal<Server | null>(account?.server ?? null);
  const serverOpen = signal(false);
  const doing = signal<"looking" | "checking" | null>(null);
  const error = signal<string | null>(null);

  const provider = computed(() => engine.provider(email().trim()));
  const server = () => chosen() ?? provider()?.server ?? null;
  const ready = () =>
    /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email().trim()) && password() !== "" && !(provider() && !provider()!.server);

  async function submit() {
    if (!ready() || doing()) return;
    const address = email().trim();
    error.set(null);
    try {
      if (!server()) {
        doing.set("looking");
        chosen.set((await engine.findServer(address)) ?? blank(address));
      }
      if (!server()!.imap.host || !server()!.smtp.host) {
        serverOpen.set(true);
        error.set(t("signin.noServer"));
        return;
      }
      doing.set("checking");
      const { mailbox } = await engine.signIn({
        id: account?.id ?? null,
        email: address,
        name: name().trim(),
        // Google shows app passwords in groups of four; the spaces are not part of them.
        password: provider()?.passwordPage ? password().replace(/\s/g, "") : password(),
        server: server()!,
      });
      settled(mailbox);
      signingIn.set(null);
      toast(t("signin.done", { email: address }));
    } catch (e) {
      error.set((e as Error).message);
    } finally {
      doing.set(null);
    }
  }

  return { account, email, name, password, provider, server, chosen, serverOpen, doing, error, ready, submit };
}

export type SignInForm = ReturnType<typeof signInForm>;
