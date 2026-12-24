# Design

Lihua should feel like a tidy desk with letters on it: warm paper, blue-black ink, a stamp on every envelope. Mail is reading and writing, so the words get the room and everything else steps back.

## What decides the rest

**People first.** A letter from a person gets a stamp, three lines and the top of the list. Mail from machines gets one line each, folded into one row at the bottom. Only letters from people carry the unread dot, are counted, or show on the Dock.

**A letter is somewhere, not something.** Inbox, Later or Done. There are no folders to file into and no labels to keep tidy, so there is one question per letter: am I finished with it?

**Undo, don't ask.** Everything that can be taken back happens at once and offers the way back for a few seconds. A dialog is only for what cannot be undone, such as removing an account.

**Agents are colleagues.** Whatever an agent did is marked in amber, carries its name and its reason, and has an undo next to it. A draft waits as a letter would, on the page it belongs to, not in a chat, and goes back with a word on what to change. If it is further down than the page shows, the bottom of the page leads to it, and so do the keys that would send it: nobody should say yes to what they have not seen.

**Say it once, quietly.** An empty page is one sentence. Nothing pulses, nothing congratulates, nothing sells.

## Colour

The tokens are in [`theme.json`](../theme.json), each with a light and a dark value. Paper and text are warm neutrals. Colour always means something:

| Colour | Token | Means |
| --- | --- | --- |
| Ink, blue-black | `primary` | what is new, links, what is switched on, and the one main action of a surface |
| Green | `done` | dealt with |
| Amber | `agent` | an agent did or wrote this |
| Red | `destructive` | something failed, or will be gone |

Accounts have six colours of their own, shown only as a small dot. Stamps have eight inks, picked by the sender's address, so a person always has the same one.

The canvas is opaque and holds the list and the letter. Only the sidebar is glass. Shadows are for what floats: menus, panels, toasts, the format bar.

## Type

The system font for the interface, a serif for letters: `font-letter` is New York for Latin and Songti for Chinese. It is used for page names, subjects and headings, never for controls.

Sizes: 12 for what stands in the margin, 13 for the interface, 15 on 25 for reading and writing, 20 for page names, 25 for the subject of a letter. A letter is at most 680 wide.

## Reading and sending

Every letter is set anew, in the same type and at the same width, whoever sent it. What the sender printed small and grey stays small and quiet, and so is a signature. A table of figures stays a table, and one that only held a layout together turns into paragraphs. The letters under an answer are folded away, whichever program put them there; a letter that is passed on is the point and stays. The sender's own version is one press from there, for the few that need it.

A letter that is on its way stands in its conversation from the moment it is sent, pale at first, and turns into the sent letter in the same place. If it waits for a time or for a connection, or if the server refused it, it says so right there, next to what can be done about it.

## Stamps and postmarks

A person's letter carries a perforated stamp with their initial. A machine's mail carries a plain round mark, as printed post does. When a letter is done its stamp is cancelled with two wavy lines, and the letter gets a round green postmark with the day. The app's icon is the envelope itself: two ears, tabby stripes, and a wax seal for a nose. It is also the watermark of a page that has nothing to say.

## Motion

Motion shows where something went. It is never there to be looked at, and it follows the system's setting for less of it.

| What | How long | How |
| --- | --- | --- |
| Hover and press on anything | 120 ms | colour; buttons also shrink to 0.98 |
| Menus, tooltips | 120 ms | fade and a small scale |
| Switches | 180 ms | the thumb slides, ease-out |
| Pushing a row aside | the fingers' own | what lies behind it is pale until letting go would file it, then takes its full colour with a tick in the touchpad |
| Filing a letter | 220 ms | its row fades in 140 ms, the others move up, the next letter fades in |
| Sending a letter | 220 ms | where it was written fades, and the letter fades in where it now stands. A draft that gets the user's word turns into the letter in place |
| Toasts | 240 ms | rise and fade |
| Panels: the palette, Later | NSH's own | fade, the window behind them dims |

Opening a letter and changing the page have no motion at all: they happen too often.

## Keys

Whatever is done often has a key, and one command is one function: the button, the menu, the key and the palette (⌘K) all call the same one in `src/`. Plain letters act on the open letter and rest while a reply is being written. Settings › Shortcuts lists the keys, and a button's tooltip names its own.

## Components

`ui/` is the app's own layer over `nsh/base`; screens use it and never style a button themselves. `components/` are the parts of the main window, `windows/` the other windows. State and commands are in `src/`, without any drawing. A control that `nsh/base` has is not made again: tabs, radios, a code in cells or a progress bar bring their keys, their focus and what screen readers say, and only get their looks here.

- One primary button on a surface. Everything next to it is plain or quiet.
- An icon alone always has a label, which is its tooltip and its accessible name.
- An ellipsis on an item means it asks for something more before it does anything.
- Corners get smaller from the outside in: 14 for the canvas, 10 for rows and cards, 8 for controls.

## Words

Short, plain, in the user's words. Buttons are verbs, and a button is called the same everywhere. An error says what happened and what to do about it. No exclamation marks, no "successfully", no apologies.

Chinese is written, not translated: the inbox that is "All done" is 都处理完了, and letters "waiting for you" are 等你点头. Both languages are in [`locales/app.yml`](../locales/app.yml), side by side, so nobody changes one and forgets the other.
