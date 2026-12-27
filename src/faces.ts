// What those look like who write: the pictures on their stamps, and the logos of companies.
import { computed, Picker, type Signal, signal } from "nsh";
import { trying } from "../ui/Toast";
import { accounts, mailbox, settings } from "./mail";
import { engine } from "./native";

/** How many are looked for at once. */
const AT_ONCE = 4;

const known = new Map<string, Signal<string | null>>();
/** Who is looked for next, which is whoever was shown last. */
const wanted: (() => Promise<void>)[] = [];
let looking = 0;

/** How often the user has chosen a picture themselves. */
const chosen = signal(0);
const allowed = computed(() => `${settings().remoteImages} ${settings().gravatar}`);
/** The user's own may be at any of their addresses, so with new ones it is looked for again. */
const nameOf = (address: string, company: boolean) =>
  `${address || accounts().map(({ email, aliases }) => [email, aliases])} ${company} ${allowed()}`;

/** What stands for the user in the place of an address. */
export const OWN = "";

/**
 * The picture of whoever writes from an address, or the logo of a `company`. When none is here yet and there may be one,
 * it is looked for, and comes later.
 */
export function pictureOf(address: string, company = false) {
  if (!mailbox()) return null;
  chosen();
  const name = nameOf(address, company);
  if (!known.has(name)) {
    const { picture, due } = engine.face(address, company);
    // Somebody may be let in later, and is asked for again then.
    if (!picture && !due) return null;
    known.set(name, signal(picture));
    if (due) {
      // Where nobody answers, it is tried again the next time Lihua starts.
      wanted.push(() => engine.findFace(address, company).then(known.get(name)!.set, () => {}));
      void look();
    }
  }
  return known.get(name)!();
}

/** What goes on a person's stamp instead of a drawing: a photo of them, or the logo of the company they write for. */
export function onStamp(address: string): { photo?: string; logo?: string } | null {
  const photo = pictureOf(address);
  if (photo) return { photo };
  const logo = pictureOf(address, true);
  return logo ? { logo } : null;
}

/** What an address has for a logo cannot be shown, and so is none. */
export const spoiled = (address: string) => known.get(nameOf(address, true))?.set(null);

async function look() {
  if (looking === AT_ONCE) return;
  looking++;
  for (let next = wanted.pop(); next; next = wanted.pop()) await next();
  looking--;
}

function choose(address: string, picture: string | null) {
  engine.chooseFace(address, picture);
  for (const company of [false, true]) known.delete(nameOf(address, company));
  chosen.update((times) => times + 1);
}

/** Asks for a picture to put on a person's stamp. Nothing that is found takes its place. */
export const choosePicture = (address: string) =>
  trying(async () => {
    const [picture] = await Picker.pickImages({ maxDimension: 320 });
    if (picture) choose(address, Buffer.from(await picture.file.bytes()).toString("base64"));
  });

/** Has a person keep the stamp that was drawn for them. */
export const removePicture = (address: string) => trying(async () => choose(address, null));
