# Design

Lihua is a desk at a window, with a letter on it and a cat asleep under it. One reads the letter, answers it on the sheet under it, and is done with it, and there lies the next one. Everybody knows how that goes, so there is nothing to explain first: no folders, no setup, no words of its own.

## What decides the rest

**A letter is a thing.** It is one sheet of paper, the same one while it lies under another, while it is open, and while it flies off to where it goes next. What came is on white paper and what goes out is on blue, so nobody has to ask whose words these are.

**One thing at a time.** One letter is open, and the light falls on it. Everything else is a line on the desk, there but quiet. What is not needed for that letter, or to find another one, is not on the screen.

**One press.** Every place letters can be in has its name on the rail at the left, so nothing hides under a button called More. The first letter of a page is open already, the answer begins right under it, and dealing with it opens the next. The pointer is seldom sent across the window for what comes next.

**A letter is somewhere, not something.** Inbox, Later or Done. There are no folders to file into and no labels to keep tidy, so there is one question per letter: am I finished with it? The list gets shorter until it is gone.

**People first.** A letter from a person carries a stamp and stands at the top. What machines sent stands below, notices and newsletters each for themselves: a few of them, the rest folded away, and one press is done with a whole part. Only letters from people are counted, or show on the Dock. Whoever writes for the first time waits until the user lets them in.

**What to do is written there.** The two or three things done with every letter are words, and always in the same place. What is seldom needed is an icon with its name in a tip, or stands in a menu. Keys, two fingers and the palette are faster and never the only way.

**Undo, don't ask.** Everything that can be taken back happens at once and offers the way back for a few seconds. A sheet that is closed keeps what was written on it, and leaves nothing behind if that was nothing. A dialog is only for what cannot be undone, such as removing an account.

**Agents are colleagues.** What an agent wrote is a letter on blue paper that waits under the one it answers. It carries the agent's name and its reason, and goes nowhere until the user sends it. Whoever presses Reply sees it first, with a sheet of their own beside it, and neither covers the other. If it is not right it goes back with a word on what to change, or is not wanted. Before an agent is connected, only the letter that greets and the settings speak of one.

**Trouble is said where one looks.** A letter that did not get through comes back to the top of the list, as returned mail does. An account that needs the user puts a red dot on the cat, wherever they are.

**The first minute is a letter too.** Before there is a mailbox, a letter from Lihua lies on the desk and says what this is, and one answers it on the blue sheet with one's own address. Whoever only wants to look gets a sample in which nothing is really sent.

**Say it once, quietly.** A page without letters says so in a sentence and what comes next in another. Nothing congratulates, nothing sells.

## The desk

Where things lie is worked out in one place, [`src/desk.ts`](../src/desk.ts), from the size of the window alone.

| | |
| --- | --- |
| At the left, 80 wide | the rail: blue paper to write on, every place a letter can be in, the assistants, the settings, and the cat, behind which are the mailboxes. It is always the same |
| Beside it, 284 to 392 | the list, on the desk itself: a stamp and two lines for each letter, with the field to search at its head. What is found takes the place of the list, and the open letter stays |
| Then | the open letter. It is as high as what it says, and at most 860 wide |
| Under it | the edge of the blue sheet it is answered on, along a line of holes. It opens there, and a long letter keeps a third of the room to be read by |
| At its side | the next one or two letters look out from under it, and can be taken out |
| Over it | what can be done with it, and nothing else |

A letter from a machine has no blue sheet under it, since nobody writes back to one as a rule; Reply is an icon over it. Somebody new has a question there in its place, whether they may write at all.

A new letter is written on a sheet that lies over all the room beside the list. What is no letter lies on the same desk. The sheet for a mailbox is blue, since it is the user who writes on it. The settings are one white sheet with the sections as words beside it. What the assistants did is a note they left, day by day, in the first person and with the reason.

The smallest window is 960 by 600, and nothing is hidden in it that is there in a larger one. Everything is readable at the largest text size too.

The buttons of the window lie on the desk as well: at the left on a Mac, over the rail, and mostly at the right on Windows and Linux, where what stands over the letter ends before them.

## Light and colour

The desk is a shader, [`components/light.ts`](../components/light.ts). It is drawn when something changes and costs nothing otherwise. A soft pool of light goes on to whatever is taken up next. When the inbox is empty the light of the whole window falls on the desk, with the shadows of its bars; that is all the reward there is. The colour and the slant of the light are those of the hour, and at night the moon shines. Whoever puts a letter off sees the window in the light of the time they point at: from tonight to tomorrow the moon goes down, and the sun comes up on the other side. Words are read in that light too, so its colours are only as strong as a contrast of 4.5 to 1 allows.

The tokens are in [`theme.json`](../theme.json), each with a light and a dark value. They are cool and quiet. Colour means something:

| Colour | Token | Means |
| --- | --- | --- |
| Ink, blue-black | `foreground` | what is written |
| Blue | `primary` | the one main action of a surface, what is new, what is switched on, links |
| Blue paper, and the ink on it | `blue`, `blue-ink` | what the user writes, or what is written for them |
| Green | `done` | dealt with |
| Amber | `pin` | pinned |
| Red | `destructive` | something failed, or will be gone |

Accounts have six colours of their own, shown only as a small dot. The colours of the stamps are theirs alone and are used for nothing else.

## Paper and type

Paper lies on the desk with the shade that paper has: a dark line where it touches, wider and softer shade below, and light on its cut edge (`lying()` in [`components/Paper.tsx`](../components/Paper.tsx)). What floats, such as a menu, a panel or a message, has a plain shadow and no paper.

The interface is set in the system font. The serif, `font-letter`, is for letters and never for a control: New York for Latin, Songti for Chinese. What machines sent is set in the system font too, since nobody wrote it by hand.

Sizes: 12 for what stands in the margin, 13 for small buttons, 14 for notes and controls, 15 for names and lines on the desk, 17 for reading and writing, 20 for what somebody notes at the head of a page, 25, 30 and 34 for subjects and for what the desk says. On the rail, words are 11 and take part in larger text only a little, or there would be no room for all of it.

What people write is set anew, in the same type and at the same width, whoever sent it. What the sender printed small and grey stays small and quiet, and so is a signature. A table of figures stays a table, and one that only held a layout together turns into paragraphs. The letters under an answer are folded away.

Mail that was designed, such as a newsletter, a ticket or a receipt, is shown as its sender drew it. It goes from edge to edge of the paper, and one that is too wide is made smaller. It stays light on a dark desk, unless it was made for the dark as well: to turn round the colours that somebody chose does more harm than a bright sheet. The menu of a letter shows it the other way.

## Stamps, postmarks and the cat

People get stamps, machines a plain round mark, as printed post does. A stamp says whose it is by the initial below its picture. There are thirty-five pictures and twelve sets of inks, both picked by the sender's address, so a person always has the same stamp. A photo of them takes the place of the picture and the initial. It is printed in inks of the same set, so that good photos and bad ones go together.

A company has its logo in its round mark, in the colours it is known by. Whoever writes to the user from a company has the logo on their stamp, over the initial that is their own: the shape says who writes, a person or a machine, and the logo from where. It is printed on the paper of the stamp, and one with a ground of its own fills the place of the picture to its edges. The user's own colleagues keep their pictures, since all of them would have the same logo. Photos and logos fade in over what was there before them, and nothing moves. Where there is none the picture or the letter stays.

The stamp with the cat is the user's own. It shows pale on a letter they write, and comes down on it as it is sent.

A letter that is dealt with is cancelled. The mark is the scenic date stamp of a Chinese post office, with the cat and the day, and 已处理 in place of the town.

The tabby is what the app is named after, 狸花. It sleeps under the letters, so mostly one sees a tail. It breathes once the desk is clear, and now and then the tail twitches. It is one still picture, bent by a shader where something in it moves, and it rests while the window is not in front.

## Motion

Motion shows where something came from or went. It is never there to be looked at, and nothing waits for it: every key works while things still move.

Two rules hold for all of it. Paper is opaque: it is covered, pulled out or thrown, and only ink and glass fade. And every act has one clock, so its parts never run beside each other. The springs are in [`components/motion.ts`](../components/motion.ts).

| What | How long | How | For whoever wants less motion |
| --- | --- | --- | --- |
| Hover and press on anything | 120 ms | colour; a button also gives to 0.97 | the colour is there at once |
| The place one is at | spring | its glass glides along the rail to the next | it is there |
| Opening another letter | spring | it slides in from the side it was on: the next one comes out of the pile at the right, and the ones behind it move up; the one before comes from the left, over the one that was read. Quicker than one every 220 ms, it just lies there | it lies there |
| The words of it | 180 ms | some of their ink is there at once, for no blank paper to flash up | they are there |
| The sheet of a letter | spring | takes the height of what it says now | it has it |
| Unfolding the blue sheet | spring | it opens along its holes, and the letter over it makes room. Its words come in 200 ms | it is open |
| Picking several | spring | the open letter folds up into one of them, and the others come from the list | they lie there |
| Writing a new letter | spring | the button unfolds into a blue sheet, which folds up into it again. The one time that paper fades: a letter that lies open is gone as the sheet opens over it, and is there again after it | the sheet is there |
| The first letter | spring | answered, it makes room and the blue sheet opens beside it. Put away for the sample it is stamped like any other, and the first letters are laid on the desk under it | the desk is there |
| The sheet for a mailbox | spring in, 280 ms out | over the lower edge of the window, and back there. Once the mailbox is in, the stamp comes down and it goes to the mail | it is there |
| Dealing with a letter | 560 ms | the postmark comes down in 90 ms, the paper gives under it and lies still, then it is thrown to the place on the rail where it will be found. The next key does not wait for that | it lies there with its mark for a moment, and is gone |
| Sending | 560 ms | the same with the stamp, and out over the upper edge of the window | the same |
| Putting it anywhere else | 320 ms | what gets no mark goes at once: to its place on the rail, or over the lower edge of the window if it is thrown away | it is gone after a moment |
| What it leaves behind | as it lands | its place on the rail gives a little. Only then a message at the foot of the list says what became of it, with the way back | the message is there |
| Taking back | 420 ms | it comes the way it went and is laid down where it was, and so do several that went together. An answer comes out from under its letter again | it is there |
| Pushing a row aside | the fingers' own | what will be done comes out beside it, pale until letting go would do it, then in its full colour with a tick in the touchpad. Further on it is another thing, but a flick only does the first, and what throws a letter away always takes the long way. Whoever takes it back has changed their mind, so the other side does nothing until they have let go. What goes somewhere else goes on that way, and anything else comes back | the same |
| The list, and what opens within a sheet | 220 ms | everything glides to its new place, and what comes or goes fades | it is there |
| The light | spring | goes on to what is taken up. That of a time which is pointed at falls in at the window in 600 ms, by way of all that lies between | it is there |
| The inbox is empty | 1.4 s | the light comes in slowly, as when a cloud has passed | it is there |
| The cat | 3.9 s a breath | in faster than out, and a rest after it. Its tail twitches every 6 to 19 s | it lies still |
| Messages | 240 ms | they come from the lower edge of the window and go in 160 ms | they are there |
| Menus and tooltips | 120 to 180 ms | they fade and grow a little from where they were asked for | they are there |
| Later and the palette | 120 to 180 ms | they fade. From the times to the calendar and back, Later takes its new size in 220 ms | it has its new size at once |

## Keys

Whatever is done often has a key, and one command is one function: the button, the menu, the key and the palette (⌘K) all call the same one in `src/`. Keys with ⌘, the arrows, Return and Escape always work. Plain letters act on the open letter, or on all that were picked, and rest while something is being written; they are off until the user turns them on, since a letter that was typed by mistake would send mail away. Settings › Shortcuts lists all of them, a tooltip names the key of its button, and no button has one printed on it.

## Components

`ui/` is the app's own layer over `nsh/base`, and a button, a switch or a field comes from there. Only what is part of the desk or of a sheet, such as a row, a tab or a line that leads somewhere, is made where it is used. `components/` are the parts of the main window, `windows/` the other windows. State and commands are in `src/`, without any drawing. Radios, a calendar, a code in cells or a progress bar are those of `nsh/base` too: they bring their keys, their focus and what screen readers say, and only get their looks here.

- One primary button on a surface. Everything next to it is plain or quiet.
- An icon alone always has a label, which is its tooltip and its accessible name.
- An ellipsis on an item means it asks for something more before it does anything.
- Buttons are pills, paper has corners of 8, rows and cards 12 to 14.
- Whatever fades out cannot be pressed, reached with Tab or read out any more.

## Words

Short, plain, in the user's words. Buttons are verbs, and a button is called the same everywhere. An error says what happened and what to do about it; what a server said is there for whoever can read it. No exclamation marks, no "successfully", no apologies.

Chinese is written, not translated. Both languages are in [`locales/`](../locales), side by side, so nobody changes one and forgets the other.
