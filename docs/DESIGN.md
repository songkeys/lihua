# Design

Lihua is a desk at a window, with a letter on it and a cat asleep under it. One reads the letter, answers it on the sheet under it, and is done with it, and there lies the next one. Everybody knows how that goes, so there is nothing to explain first: no setup, no words of its own.

## What decides the rest

**A letter is a thing.** It is one sheet of paper, the same one while it lies under another, while it is open, and while it flies off to where it goes next. What came is on white paper and what goes out is on blue, so nobody has to ask whose words these are.

**One thing at a time.** One letter is open, and the light falls on it. Everything else is a line on the desk, there but quiet. What is not needed for that letter, or to find another one, is not on the screen.

**One press.** Every place letters can be in is on the rail at the left, so nothing hides under a button called More. The first letter of a page is open already, the answer begins right under it, and dealing with it opens the next. The pointer is seldom sent across the window for what comes next.

**A letter is somewhere, not something.** Inbox, Later or Done, so there is one question per letter: am I finished with it? The list gets shorter until it is gone. No letter asks to be filed. Whoever likes folders has them behind one button on the rail, and putting a letter into one is another way to be done with it. A new one is made there, or by typing a name that none of them has where a letter is put away. To rename or delete one, press its name at the head of its page.

**People first.** A letter from a person carries a stamp and stands at the top. Above them lies only a sign-in code that just came, ready to copy, and what priority senders wrote: the few whom the user wants to hear from first, people or not. There are none until the user names one, and their part is there only while something lies in it. Below stand invitations to meetings, updates and newsletters, each for themselves: a few of them, the rest folded away, and one press is done with a whole part. Only letters from people and priority senders, and invitations, show on the Dock. People and newsletters that write for the first time wait until the user lets them in.

**What to do is always there.** What is done with letters most often is a row of icons over them, the same ones in the same place, Done first. They are few and never move, as the places on the rail, so nobody reads their names for long, and a tip has them. What is seldom needed stands in a menu at their end, which does not repeat them. Whatever a machine sent has Unsubscribe beside them, if it names a way. Keys, two fingers and the palette are faster and never the only way. What a press did is said where it was pressed: a button that copies something has a tick on it for two seconds.

**Undo, don't ask.** Everything that can be taken back happens at once and offers the way back for a few seconds. A sheet that is closed keeps what was written on it, and leaves nothing behind if that was nothing. While it lies open and nobody writes on it, it says what its draft says, which may be changed on a phone meanwhile. A dialog is only for what cannot be undone, such as removing an account or emptying Deleted.

**Agents are colleagues.** Nobody has to approve each thing they do. What an agent sends leaves by itself after a minute, and until then the user sees it wherever they are, and can stop it. What it only wrote is a letter on blue paper that waits under the one it answers, with the agent's name and its reason. Whoever presses Reply sees it first, and a tab beside it leads to a sheet of their own. If it is not right it goes back with a word on what to change, or is thrown away. Before an agent is connected, only the letter that greets and the settings speak of one.

**Trouble is said where one looks.** A letter that did not get through comes back to the top of the list, as returned mail does. An account that needs the user puts a red dot on the cat, wherever they are.

**The first minute is a letter too.** Before there is a mailbox, a letter from Lihua lies on the desk and says what this is. One answers it on the blue sheet: first where one's mail is to be kept, and then with one's own address. Whoever only wants to look gets a sample in which nothing is really sent.

**Say it once, quietly.** A page without letters says so in a sentence and what comes next in another. Nothing congratulates, nothing sells. A new version comes without a word and takes over when the user quits. Whoever does not want to wait for that finds a dot on the settings, and the button for it there, under the sections.

## The desk

Where things lie is worked out in one place, [`src/desk.ts`](../src/desk.ts), from the size of the window alone. How high a letter and its sheet are follows from what they say, in [`components/pile.ts`](../components/pile.ts).

| | |
| --- | --- |
| At the left, 72 wide | the rail: every place a letter can be in, the assistants, the settings, and the cat, behind which are the mailboxes. It is always the same, and counts nothing but new mail. A dot tells that an assistant did something, or waits for a word on a letter, since the user last looked, or that there is a new version |
| Beside it, 284 to 392 | the list, on the desk itself. At its head stand the name of the page, a glass to search with and blue paper to write on. The glass opens into a field over the name. What is found takes the place of the list, and the open letter stays |
| Then | the open letter. It is as high as what it says, and at most 860 wide |
| Under it | the edge of the blue sheet it is answered on, along a line of holes. It opens there and takes all that the letter leaves. A long letter keeps two fifths of the room to be read by, or what the user gives it: they can move the edge between the two, and there it stays for every other answer. A double click puts it back |
| At its side | the next one or two letters look out from under it, and can be taken out |
| Over it | what can be done with it, from its left edge on, and nothing else |

A search begins with what the user looked for last and with whom they write with. While they type, the list offers what the last words may mean before it shows what was found: a person or a company, letters with files, a page, a folder, a month. What is taken lies under the field and narrows the search down until it is pressed again, and the field is empty for the next word. Beside it lies what is asked for most, always in the same place: the page one was on, with files, unread, the last week. Whoever knows the operators of Gmail may type them, and after one, such as `has:`, there is all that can follow. The arrow keys go through what is offered and then through the letters, while the keyboard stays in the field. How often the open letter has the words is said over it: a press there, or ⌘F once more, looks through that letter alone, and Escape leads back to what was found. The list below stays as it is, whichever letter opens.

Newsletters, codes and what comes from an address that takes no answers have no blue sheet under them; Reply is in the menu over them. Somebody new has a question there in its place, whether they may write at all.

An invitation has the card there that comes with one, with three boxes to tick: Accept, Maybe or Decline. The card keeps what was ticked, and another box can be ticked at any time. The letter stays where it is, since whoever says that they come is not done with it yet. The letter over it says what one has to know first, on the leaf of a calendar and in a few lines: when, how often, where, how to join, who else comes. What was changed stands struck through beside what it is now. The email that a calendar made of all this is folded away below, and the same button folds it out and in. All letters about one meeting are one conversation, so there is one card for all of them. If an assistant looked at it first, the card says what it would answer, and why.

The top of a letter has three lines: who it is from, and to whom if that is not only the user; what it is about; and in small when it came and where it lies. That is the mailbox if there are several, the folders it is in, and when it comes back, but not what the user looks at already. A conversation that turned to something else is called as its newest letter is, here as in the list, and an older letter has its own subject before its words.

A conversation is opened at its newest letter, whoever wrote it, so one the user wrote lies there on blue paper under their own stamp, and in the list its words begin with “Me:”. Only an invitation stays on top as long as it can be answered, since its card is there, and Sent shows what the user wrote. What comes or leaves while a conversation is open does not take the place of what is being read.

The other letters lie under it as one line each, from the newest on, and open there. Each has its own buttons, to write back to it or pass it on: under its words, or at the end of its line, in the place of the date, while the pointer is there.

Whoever a letter names can be pressed. Their card has the address, says how much mail came from them and went to them, and has what can be done about them: write to them, find their mail, let them in or block them, alone or with everybody else who writes from their domain, choose the picture on their stamp. The arrow beside the sender unfolds everybody the letter went to.

A picture in a letter is looked at in the same window, in the dark, with the others of the letter to its left and right. A press on it shows it closer, and one beside it puts it back. Small ones, such as the marks in a signature, belong to the words and stay there. Copy, Save and Open stand under it, and in the menu that a right click on it has, in the letter too.

A new letter is written on a sheet as high as the room beside the list, and at most 860 wide too. Every blue sheet is put away at its upper left corner: the pointer comes from the list, and goes back there. The button beside that takes what is written into a window of its own, to lie beside the letter it answers or anything else that is open. It opens where it covers the least of that letter, and from then on where the user had it last. In the other corner is the place for the stamp, as on an envelope. What is no letter lies on the same desk. The sheet for a mailbox is blue, since it is the user who writes on it. The settings, in a window of their own, are one white sheet with the sections as words beside it. What the assistants did is a note they left, day by day, in the first person and with the reason. What they only read is told in a lower voice, all in one sentence. Every name in the note leads to what it stands for: a letter, a folder, a search, or the card of somebody.

A picture stands in the text where it was let go, pasted or picked, and any other file goes along beside it. It is 560 wide at most to begin with, so that no photo becomes a poster. A press selects it. Then its corner can be pulled, and a bar over it has three widths and the two ways out of the text: among the files that go along, or gone. The bar is in view however tall the picture is, and stays where it is while that grows and shrinks. What is attached already has a button that puts it into the text. To crop a picture, turn it or write under it is left to other programs.

Under the words stands the signature as it will arrive, and a press on it offers the others, or none. Signatures are written in the settings, on the same blue paper and with the same formats. Their lines lie close together, as on a card, and while one is written there is nothing else on that page. None has a name: it goes by what it says. HTML of the user's own lies on white, for which it was made.

A double click in the list opens a letter in a window of its own, and the main one shows what it did before. ⌘O does so with the letter that is open. It lies there as it does beside the list, with what can be done with it over it and the sheet for the answer under it, and the two fill the window however large that is. Once the letter is dealt with its window closes, and Undo opens it again. Keys and the menu bar are for the letter in the window in front.

The smallest window is 960 by 600, and nothing is hidden in it that is there in a larger one. Everything is readable at the largest text size too.

The buttons of the window lie on the desk as well: at the left on a Mac, over the rail, and mostly at the right on Windows and Linux, where what stands over the letter ends before them.

## The list

A letter from a person has three lines, and each says one thing: who wrote, in heavy type, what about, in dark ink, and how it begins, in a small and pale one. So the eye goes down the names, or down the subjects, without reading the rest. What a machine sent has the first two, for how that begins is seldom worth a line. Under a letter that an assistant noted something down about, its note is the third line, and what somebody looked for is there when it was found.

What is new has a dot at the far left, before the face of whoever wrote, and nothing else about it is different. Dots, faces and words each stand in a column of their own, and the names of the parts begin where the faces do. The time is at the end of the first line. Where the pointer is, three buttons take its place and cover nothing else.

## What comes meanwhile

New mail is told of once, and where the user is. While they are in one of Lihua's windows, a card comes in at the top right of it, over the stamp and clear of every button. It says who wrote, what about, in heavy type, and how it begins, or has the code to copy. A press on it opens the letter. Below the words are buttons for what is likely to be done about it, the likeliest first and never more than three, and a press on one of them does it without turning to the letter: let somebody new in or block them, answer an invitation, have an assistant reply, or file the letter as done. Only Reply leads to it. The card goes by itself after eight seconds, though not from under the pointer, and at once when its letter is read somewhere else. If it answers the letter that lies open, a line over the end of that says so instead. While they are in another app, the system tells of it with the same words, the same buttons and the face of whoever wrote.

What an assistant is sending is there for a minute before it leaves, over all other apps, since the user is mostly in one of those while an assistant works. Each letter has a slip at the lower right, for the system tells of things at the upper one. It says whose letter goes to whom, what about, and how long it is still here, and has the button that stops it. It takes neither the keyboard nor the clicks beside it. A press has the letter itself come out over that, as it will arrive. Nothing that was there moves, so Stop stays where it is. Once stopped, the slip says where the letter lies now, and has Edit in the place of Stop, which the second press of two does not reach. What has left says so for a moment. Where no window lies over all others, which is on Linux, phones and tablets, the slips lie at the foot of the list, and on Linux the system tells of the letter too while the user is somewhere else.

## On phones and tablets

The same letters on the same desk, laid for fingers. The size of the window decides how, so an iPad in a narrow window is a phone, and a phone that unfolds is a tablet. [`phone/`](../phone) has the pages of a small screen and the docks. All else is what a computer has.

**What is pressed often is where the thumbs are.** There is no room for a rail and a row of icons, so a dock of glass lies at the foot, and beside it a round piece of blue paper to write on. The glass is white by day and dark by night, thick enough for its words to be read over a letter of any colour. The dock has five places that never move. In the list they are the inbox, Later, Done, the search and, behind the cat, everywhere else. Over a letter they are what becomes of it: back, Later, Done, Delete and the rest. So a letter goes where it will be found. Unsubscribe has no place among them and stands under the subject, beside the date. Whoever looks for something types in the dock, right over the keys.

**A phone has one of the two.** The list is always there, and the open letter lies over it until it is pushed off to the right. It is one long page with the blue strip at its foot. Two fingers make all of it larger. The sheet to write on comes up from below, and is pulled down to be put away with all that is on it. Menus and questions come up as a card, with what is done most in a row at its top, and some of the page is always left to see over it.

**A tablet has both,** each with a dock under it, one for each hand. The letter follows the list as it does on a computer, and menus and questions hang from what was pressed. With a keyboard it goes by the same keys too, and an iPad has them in its menu bar.

**A phone that folds** keeps a column free at its side, for the clock and for what is pressed. A dock stands on end in it, and the letters have all of the height. Open, it is a tablet. Half open and held like a book, the list ends where the fold is and the letter begins after it. What somebody is writing goes on, whichever way it is folded.

**On its side** a phone is not a small tablet, but as low as it was narrow. Whoever writes there finds what else there is to press beside whom the letter is to, and the page goes on right under it, so some lines are left to see over the keyboard.

**While Lihua is not open** the system tells of new mail, with the same words as a card, the same buttons, and the face of whoever wrote in the place of Lihua's icon, which is at its corner then. On Android with a Lihua server that is a few seconds after a letter came. Otherwise the phone decides how often Lihua may look, and it can be a while. If several came meanwhile there is one sound, and what matters most lies on top. What was put off is told of when its time has come, for that the phone knows beforehand. A press leads to the letter, which has the code to copy if there is one. A button deals with it without Lihua coming up. Only Reply leads there, and on an iPhone Copy Code, since nothing can be copied there by an app that is not in front. Before an answer to an invitation leaves, the phone wants to know that it is its owner who pressed. What was told goes away once the letter is read, on any device.

**Android** has a way back of its own, a button or a push from the edge. It takes one step at a time: out of what is open, from another page to the inbox, and only from there out of the app. The dock is solid, since Android could only show a letter through glass by drawing all of it at once, and a long one is too long for that. And a file can be put in a place one chooses as well as handed to another app, which on an iPhone is one and the same sheet.

A press that is held opens the menu of a row, a file, a picture or an older letter. In that of a row one also begins to pick several. Pushing a row aside does what it does on a touchpad. What stands in the rows is one to three points larger than on a computer and follows the size that is set for the whole phone, and whatever is pressed has 44 points or more.

## Light and colour

The desk is a shader, [`components/light.ts`](../components/light.ts). It is drawn when something changes and costs nothing otherwise. A soft pool of light goes on to whatever is taken up next. When a page is empty the light of the whole window falls on the desk, with the shadows of its bars; that is all the reward there is. The colour and the slant of the light are those of the hour, and at night the moon shines. Whoever puts a letter off sees the window in the light of the time they point at: from tonight to tomorrow the moon goes down, and the sun comes up on the other side. Words are read in that light too, so its colours are only as strong as a contrast of 4.5 to 1 allows.

The tokens are in [`theme.json`](../theme.json), each with a light and a dark value. They are cool and quiet. What is blue there is the colour of the desk, and the user can have another one: lilac, rose, amber, moss or slate. [`src/colors.ts`](../src/colors.ts) turns every blue to that hue, the light on the desk and the shadow of the cat too, and leaves it as light as it was. So whatever can be read in one of them can be read in all, and nobody has to draw six. What has a meaning keeps its colour:

| Colour | Token | Means |
| --- | --- | --- |
| Ink, blue-black | `foreground` | what is written |
| Pale ink | `aside` | what is only glanced at in the list: how a letter begins, when it came, how many there are |
| Blue | `primary` | the one main action of a surface, what is new, what is switched on, links |
| Blue paper, and the ink on it | `blue`, `blue-ink` | what the user writes, or what is written for them |
| Green | `done` | dealt with, or somebody comes |
| Amber | `pin` | pinned, or somebody may come |
| Red | `destructive` | something failed or will be gone, or somebody does not come |
| Black | `night`, `night-ink` | around a picture that is looked at, by day too |

Accounts have six colours of their own, shown only as a small dot. The colours of the stamps are theirs alone and are used for nothing else.

## Paper and type

Paper lies on the desk with the shade that paper has: a dark line where it touches, wider and softer shade below, and light on its cut edge (`lying()` in [`components/Paper.tsx`](../components/Paper.tsx)). What floats, such as a menu, a panel or a message, has a plain shadow and no paper.

The interface is set in the system font. The serif, `font-letter`, is for letters and for the lines of blue paper that one writes on: on a Mac New York for Latin, Songti for Chinese, on Windows Sitka and Microsoft YaHei. What machines sent is set in the system font too, since nobody wrote it by hand.

Sizes: 12 for what stands in the margin, 13 for small buttons and how a letter begins, 14 for notes, controls and what a letter is about, 15 for names, lines on the desk and what machines wrote, 17 for reading and writing letters, 20 for a subject that is being written or was picked, 25 for subjects and headings, 34 for what the desk says. The numbers on the rail are 11 and take part in larger text only a little, or there would be no room for them.

What people write is set anew, in the same type and at the same width, whoever sent it. What the sender printed small and grey stays small and quiet, and so is a signature. A table of figures stays a table, and one that only held a layout together turns into paragraphs. The letters under an answer are folded away.

Mail that was designed, such as a newsletter, a ticket or a receipt, is shown as its sender drew it. It goes from edge to edge of the paper, and one that is too wide is made smaller. On a phone it is made narrower instead, for the words to keep their size: what took half of it still takes half, and lines break sooner. [Gmail did that first](https://android.googlesource.com/platform/packages/apps/UnifiedEmail/+/refs/heads/main/assets/script.js). A picture that comes late is uncovered from its top, and what is below it glides down. It stays light on a dark desk, unless it was made for the dark as well: to turn round the colours that somebody chose does more harm than a bright sheet. The menu of a letter changes between this and its words alone.

On real paper, or in a PDF, a letter looks as it does on the desk, but always in the light. A whole conversation goes one letter below the other, from the newest on. Nobody can press paper, so what the screen shows after a press stands there from the start: the address, everybody it went to, the day in full, when and where to meet, and what the attached files are called. What was quoted is there if the user had unfolded it. The printer and the size of the paper are asked for by the system, and every system makes its PDFs there.

## Stamps, postmarks and the cat

People get stamps, machines a plain round mark, as printed post does. A stamp says whose it is by the initial below its picture. There are thirty-five pictures and twelve sets of inks, both picked by the sender's address, so a person always has the same stamp. A photo of them takes the place of the picture and the initial. It is printed in inks of the same set, so that good photos and bad ones go together.

A company has its logo in its round mark, in the colours it is known by. Whoever writes to the user from a company has the logo on their stamp, over the initial that is their own: the shape says who writes, a person or a machine, and the logo from where. It is printed on the paper of the stamp, and one with a ground of its own fills the place of the picture to its edges. Photos and logos fade in over what was there before them, and nothing moves. Where there is none the picture or the initial stays.

Where somebody is only one line of many, as in the list, there is no room for a stamp and all that is on it. There stands one thing alone: their photo, the logo of their company, or what is drawn on their stamp. A person is round, and a machine has the corners of an app.

The stamp with the cat is the user's own, until there is a photo of them: one they put at Gravatar, or chose in the settings or on their own card. Nobody else sees it. It shows pale on a new letter, and comes down on every one as it is sent.

A letter that is dealt with gets a postmark. It is the scenic date stamp of a Chinese post office, with the cat and the day, and 已处理, or DONE in English, in place of the town.

The tabby is the other meaning of the name: Lihua is 李华, who signs the first letter, and 狸花, the tabby cat. It sleeps under the letters, so mostly one sees a tail. It breathes once the desk is clear, and now and then the tail twitches. It is one still picture, bent by a shader where something in it moves, and it rests while the window is not in front.

The icon is that cat from above, curled up on the desk in the light of the window, and curled up into an @: its head is the a, and the back and the tail go round it. The cat on the rail is the same one without the desk. [`art/icon.py`](../art/icon.py) draws them.

## Motion

Motion shows where something came from or went. It is never there to be looked at, and nothing waits for it: keys work while things still move. Only sending waits until a letter has lain there for 0.7 s, so that a second press does not send the next one.

Two rules hold for all of it. Paper is opaque: it is covered, pulled out or thrown, and only ink and glass fade. And every act has one clock, so its parts never get out of step. Most of the springs are in [`components/motion.ts`](../components/motion.ts).

| What | How long | How | For whoever wants less motion |
| --- | --- | --- | --- |
| Hover and press on anything | 120 ms | colour; a button also gives to 0.97. What the arrow keys go through, as in a menu, lights up at once | the colour is there at once |
| The place one is at | spring | its glass glides along the rail to the next | it is there |
| Opening another letter | spring | it slides in from the side it was on: the next one comes out of the pile at the right, which stays where it is; the one before comes from the left, over the one that was read. Quicker than one every 220 ms, it just lies there | it lies there |
| The words of it | 180 ms | some of their ink is there at once, so that no blank paper flashes up | they are there |
| The sheet of a letter | spring | takes the height of what it says now | it has it |
| Unfolding the blue sheet | spring | it opens along its holes, and the letter over it makes room. Its words come in 200 ms | it is open |
| Picking several | spring | the open letter folds up into one of them, and the others come from the list | they lie there |
| Writing a new letter | spring | the button unfolds into a blue sheet, which folds up into it again, or flies to Drafts if something is written on it. Here paper fades, as it does under the sheet for a mailbox and when several are picked: a letter that lies open is gone as the sheet opens over it, and is there again after it | the sheet is there |
| The first letter | spring | answered, it makes room and the blue sheet opens beside it. Put away for the sample it gets its postmark like any other, and the first letters are laid on the desk under it | the desk is there |
| The sheet for a mailbox | spring in, 280 ms out | over the lower edge of the window, and back there. Once the mailbox is in, the stamp comes down and it goes to the mail | it is there |
| Dealing with a letter | 560 ms | the postmark comes down in 90 ms, the paper gives under it and lies still, then it is thrown to the place on the rail where it will be found. The next key does not wait for that | it lies there with its mark for a moment, and is gone |
| Sending | 560 ms | the same with the stamp, and out over the upper edge of the window, or to Drafts if it is to leave later | the same |
| Putting it anywhere else | 320 ms | what gets no mark goes at once: to its place on the rail or, for a draft that is thrown away, over the lower edge of the window | it is gone after a moment |
| What it leaves behind | as it lands | its place on the rail swells for a moment. Only then a message at the foot of the list says what became of it, with the way back | the message is there |
| Taking back | 420 ms | it comes the way it went and is laid down where it was, and so do several that went together. An answer comes out from under its letter again | it is there |
| Pushing a row aside | the fingers' own | what will be done comes out beside it, pale until letting go would do it, then in its full colour with a tick in the touchpad. Further on it is another thing: the colour turns into that of the other little by little, and wholly only once letting go would do it. A flick only does the first, and what throws a letter away takes the long way unless the user chose otherwise (Settings › Swipes). Taken back, it does nothing. Fingers that go on to the other side without letting go find what is there, but it counts only after a moment, since whoever takes a row back often goes too far. What goes somewhere else goes on that way, and anything else comes back | the same |
| A picture | spring, back in 260 ms | it comes out of its letter from where it lies there, and goes back to it. The window goes dark and light again with it, and what lies beside the picture is a push away | it is there |
| Searching | spring | the glass opens into a field over the name of the page | the field is there |
| The list, and what opens within a sheet | 220 ms | everything glides to its new place, and what comes or goes fades. Another letter of the conversation unfolds on a spring | it is there |
| The light | spring | goes on to what is taken up. That of a time which is pointed at falls in at the window in 600 ms, by way of all that lies between | it is there |
| A page is empty | 1.4 s | the light comes in slowly, as when a cloud has passed | it is there |
| The cat | 3.9 s a breath | in faster than out, and a rest after it. Its tail twitches every 6 to 19 s | it lies still |
| Messages | 240 ms | they come from the lower edge of the window and go in 160 ms | they are there |
| New mail | 240 ms | its card comes in from the right, on a phone from above, and goes in 160 ms | it is there |
| Menus, tooltips and panels | 120 to 180 ms | they fade and grow a little from where they were asked for. A panel that goes on to another question, as Later does from the times to the calendar, takes its new size in 220 ms | they are there, and a panel has its new size at once |
| The palette | 200 ms | it fades | it is there |

## Keys

Whatever is done often has a key, and one command is one function: the button, the menu, the key and the palette (⌘K) all call the same one in `src/`. Keys with ⌘, the arrows, Space, Return, Delete and Escape work from the start, though those that deal with the open letter rest while something is being written. Plain letters act on it too, or on all that were picked; they are off until the user turns them on, since a key pressed by mistake would put mail away. Settings › Shortcuts lists them, a tooltip names the key of its button, and no button has one printed on it.

Space reads on. It goes down the open letter, and from its end to what came with it; with the pointer on an attachment it looks into that one at once. In a list of files it looks into the one that is lit. A Mac shows all of them in its own panel, where the arrows go from one to the next and Space closes it again. Elsewhere pictures open over the window, and anything else only opens in its own app, which takes a press.

There they can also be changed: a press on a key waits for the new one. A command has one with ⌘ and one without, and the key itself says which of the two it takes the place of. Whatever had it goes without, with a way back in the toast. Those that stand for the same thing everywhere are fixed and cannot be given to anything else: the arrows with J and K, Space, Return, Delete, Escape, and what the system and the editor use.

## Components

`ui/` is the app's own layer over `nsh/base`, and a button, a switch or a field comes from there. Only what is part of the desk or of a sheet, such as a row, a tab or a line that leads somewhere, is made where it is used. `components/` are the parts that windows are made of, `windows/` those beside the main one. State and commands are in `src/`, without any drawing. Radios, a calendar, a code in cells or a progress bar are those of `nsh/base` too: they bring their keys, their focus and what screen readers say, and only get their looks here.

- One primary button on a surface. Everything next to it is plain or quiet.
- An icon alone always has a label, which is its tooltip and its accessible name.
- What is switched on is seen at a glance: the pin of a letter that is pinned is filled and has its colour, that of any other is an outline. In words, what takes something back has an icon of its own.
- An ellipsis on an item means it asks for something more before it does anything.
- Menus are drawn here too, with the icons that the buttons have, and one is open at a time. The keys in it are for what the menu is about and not for the open letter, and a press beside it only closes it. The menu bar, the menus on the Dock and in the tray and that of a field one writes in stay the system's.
- Buttons are pills, paper has corners of 8, rows and cards 10 to 14.
- Nothing moves because something is chosen or read. What is chosen gets a colour or a ring but no heavier letters, and what shows one of several words has room for the widest.
- Whatever fades out cannot be pressed, reached with Tab or read out any more.

## Words

Short, plain, in the user's words. A button says in a word or two what it does, and is called the same everywhere. Menus and the palette, which are read without what is around them, may say it in full: Mark as Done, New Email. An error says what happened and what to do about it; what a server said is there for whoever can read it. No exclamation marks, no "successfully", no apologies.

Chinese is written, not translated. Both languages are in [`locales/`](../locales), side by side, so nobody changes one and forgets the other.
