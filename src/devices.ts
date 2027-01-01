// What gets at the user's mail on their Lihua server: their devices, and
// agents that work there by themselves.
import { cleanup, effect, resource, signal } from "nsh";
import { t } from "nsh/i18n";
import { confirm } from "../ui/confirm";
import { meanwhile, trying } from "../ui/Toast";
import { forget, tidy } from "./letters";
import { closed, cutOff, following, load, loads } from "./mail";
import { type Code, engine, type Following, type Level, type Mailbox, type Token } from "./native";
import { hostOf } from "./text";
import { section, showMain } from "./windows";

/** Those the server lets in, as long as it can be asked. It is when something has changed: one may have come meanwhile. */
export function letIn() {
  const tokens = resource(
    () => !cutOff() && loads(),
    () => engine.tokens(),
  );
  const only = (agent: boolean) => tokens()?.filter((token) => token.agent === agent) ?? [];

  async function remove(token: Token) {
    const of = token.agent ? "agents.direct.remove" : "devices.remove";
    if (!(await confirm(t(`${of}.title`, { name: token.name }), t(`${of}.note`), t("devices.remove")))) return;
    await trying(() => engine.revoke(token.id));
    tokens.refetch();
  }

  /** Gives an agent a token, which the server does not show again. By then it is among the others. */
  async function add(name: string, level: Level) {
    const made = await trying(() => engine.letAgentIn(name, level));
    if (!made) return;
    load();
    await engine.tokens().then(tokens.mutate, () => {});
    return made;
  }

  return { devices: () => only(false), agents: () => only(true), refetch: tokens.refetch, add, remove };
}

type LetIn = ReturnType<typeof letIn>;

/** The code that lets another device in, while it is shown. It goes away once one has come in, or none may any more. */
export function pairing({ devices, refetch }: LetIn) {
  const shown = signal<(Code & { before: Set<string> }) | null>(null);

  async function show() {
    const code = await trying(engine.newCode);
    if (code) shown.set({ ...code, before: new Set(devices().map(({ id }) => id)) });
  }

  effect(() => {
    const until = shown()?.until;
    if (!until) return;
    const asking = setInterval(() => (Date.now() < until ? refetch() : shown.set(null)), 3000);
    cleanup(() => clearInterval(asking));
  });
  effect(() => {
    if (shown() && devices().some(({ id }) => !shown()!.before.has(id))) shown.set(null);
  });

  return { shown, show };
}

/** Leads the other device here with a code. The page there hands it on to the app, and `linkThis` takes it. */
export const linkWith = (server: string, code: string) => `${server}link#${code}`;

/** Waits until this computer has nothing of the server's any more, and shows the letter that greets. */
async function left(saying: string, work: () => Promise<Mailbox>) {
  tidy();
  await meanwhile(saying, closed(work()));
  forget();
  section.set("general");
  showMain();
}

/** Lets go of the server. If it cannot be told, what it has not heard of would be lost, and the user decides. */
export async function unlink({ server }: Following) {
  const host = hostOf(server);
  if (!(await confirm(t("devices.unlink.title", { host }), t("devices.unlink.note"), t("devices.unlink")))) return;
  try {
    await left(t("devices.unlinking"), () => engine.leave(false));
  } catch (error) {
    const count = following()?.waiting;
    const lost = count ? t("devices.unlink.lost", { count }) : t("devices.unlink.unheard");
    const why = `${(error as Error).message}\n${lost}`;
    const anyway = await confirm(t("devices.unlink.still"), why, t("devices.unlink.anyway"));
    if (anyway) await trying(() => left(t("devices.unlinking"), () => engine.leave(true)));
  }
}

/** Has the server delete all it has of the user, and lets go of it. */
export async function moveOut({ server }: Following) {
  const host = hostOf(server);
  const sure = await confirm(
    t("devices.moveOut.title", { host }),
    t("devices.moveOut.text", { host }),
    t("devices.moveOut.yes"),
  );
  if (sure) await trying(() => left(t("devices.movingOut"), engine.moveOut));
}
