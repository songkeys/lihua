// Asks one of the user's AI assistants about letters: opens its app with a line that says how to read them, for the user
// to go on from. Lihua's own command does the reading, so nothing of a letter is in there.
import { Clipboard, effect, lifecycle, openUrl } from "nsh";
import { t } from "nsh/i18n";
import type { Items } from "../ui/Menu";
import type { IconName } from "../ui/icons";
import { toast } from "../ui/Toast";
import { touch } from "../ui/touch";
import { accountOf, following, mailbox, settings, stored } from "./mail";
import { engine, type Opener, type Thread } from "./native";
import { openSettings } from "./windows";

/**
 * The apps, each with the link that opens it. One that ends in `=` takes the words along, and none of these sends them
 * before the user does. The others take none from outside, so theirs are copied for the user to paste.
 */
const apps: [name: string, link: string, icon?: IconName][] = [
  ["Claude", "claude://code/new?q="],
  ["ChatGPT", "codex://new?prompt="],
  ["T3 Code", "t3code://new?prompt="],
  ["Grok Bot", "grokbot://app/v1/prompt?text="],
  // It was called Cursor.
  ["Grok Build", "cursor://anysphere.cursor-deeplink/prompt?text="],
  ["GitHub Copilot", "ghapp://session/new?prompt="],
  ["Antigravity", "antigravity://open?prompt="],
  ["Conductor", "conductor://prompt="],
  ["Zed", "zed://agent?prompt="],
  ["Orca", "orca://"],
  ["Hermes", "hermes://launch"],
  ["OpenClaw", "openclaw://dashboard"],
  ["OpenCode", "opencode://"],
  // It runs in a terminal, and what opens that has no icon.
  ["Claude Code", "claude-cli://open?q=", "square-terminal"],
];
/** Grok Bot takes no more. */
const MOST = 1000;

const scheme = (link: string) => link.slice(0, link.indexOf(":"));
const openers = stored<Opener[]>([]);

/** Knows which of them are on this computer. There may be another one whenever the user goes away and comes back. */
export const followAssistants = () =>
  effect(() => {
    lifecycle();
    if (!settings().agents) return;
    void engine.openers(apps.map(([, link]) => scheme(link))).then(openers.set);
  });

/** Assistants work on computers. Mail that is only on a phone or a tablet is out of their reach. */
export const reach = () => !touch || following() !== null || mailbox() === "sample";

/** Whether assistants may read them. */
export const readable = (them: Thread[]) =>
  reach() && settings().agents && them.every(({ accountId }) => accountOf(accountId)?.agentLevel !== "off");

/** How to read these letters, in one line. */
function words(them: Thread[]) {
  const tool = engine.command();
  // One that is not installed is where the app has it, and works from there.
  const name = !tool || tool.installed ? "lihua" : tool.carried.includes(" ") ? `"${tool.carried}"` : tool.carried;
  const ids = them.map(({ id }) => id).join(" ");
  const command = `${name}${mailbox() === "sample" ? " --demo" : ""} show ${ids}`;
  return t(them.length > 1 ? "ask.words.several" : "ask.words", { command, count: them.length });
}

async function ask(name: string, link: string, them: Thread[]) {
  const line = words(them);
  const copy = () => {
    void Clipboard.writeText(line);
    toast(t("ask.copied", { name }));
  };
  const takes = link.endsWith("=");
  const along = takes && line.length <= MOST;
  if (!along) copy();
  const { opened } = await openUrl(along ? link + encodeURIComponent(line) : takes ? `${scheme(link)}://` : link);
  if (along && !opened) copy();
}

/** Those that are here, for these letters. */
export const assistants = (them: Thread[]) =>
  apps.flatMap(([name, link, icon]) => {
    const app = openers().find((one) => one.scheme === scheme(link));
    if (!app) return [];
    return [{ name, icon, picture: app.icon, pastes: !link.endsWith("="), ask: () => void ask(name, link, them) }];
  });

export const askItems = (them: Thread[]): Items => [
  assistants(them).map(({ name, icon, picture, pastes, ask }) => ({
    label: t("ask.one", { name }),
    icon: icon ?? (picture ? undefined : "app-window"),
    picture: icon ? undefined : (picture ?? undefined),
    aside: pastes ? t("ask.paste") : undefined,
    onSelect: ask,
  })),
  [
    {
      label: t("ask.copy"),
      icon: "copy",
      onSelect: () => {
        void Clipboard.writeText(words(them));
        toast(t("said.copied.quietly"));
      },
    },
    ...(engine.command()?.installed === false
      ? [{ label: t("ask.settings…"), icon: "settings", onSelect: () => openSettings("agents") } as const]
      : []),
  ],
];
