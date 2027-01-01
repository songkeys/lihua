CREATE TABLE accounts (
  id TEXT PRIMARY KEY,
  position INTEGER NOT NULL,
  email TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL,
  label TEXT NOT NULL,
  color INTEGER NOT NULL,
  -- the signature that its letters end with by themselves, or nothing
  signature TEXT NOT NULL DEFAULT '',
  -- other addresses its mail comes to, and may be written from
  aliases TEXT NOT NULL DEFAULT '[]',
  agent_level TEXT NOT NULL DEFAULT 'send',
  -- what of its mail the user is told of at once
  notify TEXT NOT NULL DEFAULT 'everything',
  -- whether the user signs in to their server with it
  signs_in INTEGER NOT NULL DEFAULT 0,
  server TEXT,
  synced_at INTEGER,
  error TEXT,
  -- until when what was read from its server would have taken at the pace that
  -- old mail comes in
  read_until INTEGER NOT NULL DEFAULT 0,
  -- its password, where there is no keychain: only readable with a key that is
  -- kept somewhere else
  sealed BLOB,
  -- on a device: how much older spam and deleted mail there is, by its server
  older_spam INTEGER NOT NULL DEFAULT 0,
  older_trash INTEGER NOT NULL DEFAULT 0,
  -- the names of the user's folders at the mail service, and whether a letter
  -- can be in several of them
  folders TEXT NOT NULL DEFAULT '[]',
  labels INTEGER NOT NULL DEFAULT 0,
  -- what the service refused last of what the user did to a folder: when, which
  -- folder, and why
  refused TEXT
) STRICT;

-- What the user ends their letters with.
CREATE TABLE signatures (
  id TEXT PRIMARY KEY,
  made_at INTEGER NOT NULL,
  -- as Markdown, like a draft, or the user's own HTML
  body TEXT NOT NULL,
  html INTEGER NOT NULL,
  -- its pictures, each with what is in it
  files TEXT NOT NULL
) STRICT;

-- Every address that is the user's own.
CREATE VIEW own (address) AS
  SELECT email FROM accounts UNION ALL SELECT value FROM accounts, json_each(aliases);

-- A mailbox on the server, and how far it has been read (RFC 4549).
CREATE TABLE mailboxes (
  id INTEGER PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES accounts ON DELETE CASCADE,
  -- null for a folder that was made here, until the server has it too
  name TEXT,
  role TEXT NOT NULL,
  -- what the user calls it, if it is a folder of theirs
  folder TEXT,
  -- how often the server was told in vain that the user has made this folder,
  -- calls it something else or, where `folder` is null, has deleted it. Null
  -- when there is nothing to tell
  tries INTEGER,
  uid_validity INTEGER,
  uid_next INTEGER,
  mod_seq INTEGER,
  -- how many of the oldest messages in it were never listed
  older INTEGER NOT NULL DEFAULT 0,
  -- the user has emptied it: the server is to delete those of them below this uid
  emptied INTEGER,
  -- how many there were at the last look, if that accounts for all of them, and
  -- when that was a look at the whole list
  count INTEGER,
  listed_at INTEGER,
  -- where to go on from, in the words of a service that has no uids (Microsoft)
  cursor TEXT,
  UNIQUE (account_id, name)
) STRICT;

CREATE TABLE threads (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES accounts ON DELETE CASCADE,
  -- decided by the user, an agent or the server
  place TEXT NOT NULL,
  later_until INTEGER,
  woken_at INTEGER,
  -- something in it was moved on the server and it has not been placed since
  unsettled INTEGER NOT NULL DEFAULT 0,
  -- it was in Spam or Trash when the user emptied that. Nobody sees it any more,
  -- and it goes once the server has deleted it
  gone INTEGER NOT NULL DEFAULT 0,
  muted INTEGER NOT NULL DEFAULT 0,
  note TEXT,
  -- worked out from its messages, for lists
  pinned INTEGER NOT NULL DEFAULT 0,
  folders TEXT NOT NULL DEFAULT '[]',
  kind TEXT NOT NULL DEFAULT 'person',
  senders TEXT NOT NULL DEFAULT '[]',
  recipients TEXT NOT NULL DEFAULT '[]',
  address TEXT NOT NULL DEFAULT '',
  subject TEXT NOT NULL DEFAULT '',
  snippet TEXT NOT NULL DEFAULT '',
  date INTEGER NOT NULL DEFAULT 0,
  sort_at INTEGER NOT NULL DEFAULT 0,
  sent_at INTEGER,
  count INTEGER NOT NULL DEFAULT 0,
  unread INTEGER NOT NULL DEFAULT 0,
  has_attachments INTEGER NOT NULL DEFAULT 0,
  code TEXT,
  -- what the last letter about a meeting in it says, but for notes and guests
  meeting TEXT,
  -- the address of the priority sender who wrote last in it
  priority TEXT
) STRICT;
CREATE INDEX threads_by_place ON threads (place, sort_at DESC);
-- The inbox in its order, and all it takes to count it.
CREATE INDEX threads_to_count ON threads (place, pinned DESC, sort_at DESC, kind, unread, account_id, priority);
CREATE INDEX threads_by_date ON threads (date DESC);
CREATE INDEX threads_sent ON threads (sent_at DESC) WHERE sent_at IS NOT NULL;
CREATE INDEX threads_pinned ON threads (date DESC) WHERE pinned;
CREATE INDEX threads_in_folders ON threads (date DESC) WHERE folders <> '[]';
CREATE INDEX threads_unread_in_folders ON threads (folders, account_id, gone) WHERE unread AND folders <> '[]';
CREATE INDEX threads_by_address ON threads (address);
CREATE INDEX threads_to_settle ON threads (account_id) WHERE unsettled;

CREATE TABLE messages (
  -- higher than that of any before it, also of those that are gone
  row INTEGER PRIMARY KEY AUTOINCREMENT,
  id TEXT NOT NULL UNIQUE,
  thread_id TEXT NOT NULL REFERENCES threads ON DELETE CASCADE,
  account_id TEXT NOT NULL,
  -- its Message-ID and those it mentions, which only answering it takes
  rfc_id TEXT NOT NULL DEFAULT '',
  refs TEXT NOT NULL DEFAULT '[]',
  from_name TEXT NOT NULL,
  from_address TEXT NOT NULL,
  recipients TEXT NOT NULL,
  subject TEXT NOT NULL,
  date INTEGER NOT NULL,
  kind TEXT NOT NULL,
  code TEXT,
  snippet TEXT NOT NULL,
  unsubscribe TEXT,
  -- the meeting it asks the user to, calls off or answers
  meeting TEXT,
  unread INTEGER NOT NULL,
  pinned INTEGER NOT NULL DEFAULT 0,
  -- the names of the user's folders it is in
  folders TEXT NOT NULL DEFAULT '[]',
  outgoing INTEGER NOT NULL,
  -- 1 when it came while Lihua was there, 2 when that is worth telling the user
  news INTEGER NOT NULL DEFAULT 0,
  -- 1 when its words are not here but may be had, 2 when somebody waits for them
  lacking INTEGER NOT NULL DEFAULT 1
) STRICT;
CREATE INDEX messages_by_thread ON messages (thread_id, date);
CREATE INDEX messages_by_rfc_id ON messages (account_id, rfc_id);
CREATE INDEX messages_to_fill ON messages (account_id, date) WHERE lacking;
CREATE INDEX messages_waited_for ON messages (account_id, date) WHERE lacking = 2;

-- The words of a message, by its row. They take most of the room, and a
-- message can be here without them.
CREATE TABLE bodies (
  row INTEGER PRIMARY KEY REFERENCES messages ON DELETE CASCADE,
  -- 'beginning' as long as the rest of a long one is missing
  held TEXT NOT NULL,
  -- what its author wrote, and the earlier mail quoted under it
  text TEXT NOT NULL,
  history TEXT NOT NULL,
  -- as its sender laid it out, compressed
  html BLOB
) STRICT;

-- Every Message-ID a conversation contains or mentions, so a message finds
-- its conversation whichever of them arrives first, and the UID of a meeting it
-- is about after `uid `, since letters about that mention no others. A message
-- that was never seen but in Spam or Trash has none here: nothing that comes may
-- join it.
CREATE TABLE refs (
  account_id TEXT NOT NULL,
  rfc_id TEXT NOT NULL,
  thread_id TEXT NOT NULL REFERENCES threads ON DELETE CASCADE,
  PRIMARY KEY (account_id, rfc_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX refs_by_thread ON refs (thread_id);

-- Where the server keeps each message, and the flags it has there.
CREATE TABLE locations (
  mailbox_id INTEGER NOT NULL REFERENCES mailboxes ON DELETE CASCADE,
  uid INTEGER NOT NULL,
  message_id TEXT NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
  seen INTEGER NOT NULL,
  flagged INTEGER NOT NULL,
  PRIMARY KEY (mailbox_id, uid)
) STRICT, WITHOUT ROWID;
CREATE INDEX locations_by_message ON locations (message_id);

-- The uids of messages whose service has only names for them. Lihua gives them
-- out: what came later has a higher one, and moving changes none.
CREATE TABLE numbers (
  account_id TEXT NOT NULL REFERENCES accounts ON DELETE CASCADE,
  name TEXT NOT NULL,
  uid INTEGER NOT NULL,
  PRIMARY KEY (account_id, name),
  UNIQUE (account_id, uid)
) STRICT, WITHOUT ROWID;

-- What the server does not know yet: one row for each thing about a message
-- that should be different there. A later change replaces an earlier one, and
-- undoing it in time leaves nothing to do.
CREATE TABLE wants (
  message_id TEXT NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
  what TEXT NOT NULL,
  value TEXT NOT NULL,
  tries INTEGER NOT NULL DEFAULT 0,
  error TEXT,
  PRIMARY KEY (message_id, what)
) STRICT, WITHOUT ROWID;

-- The accounts, each with what is wrong with it: the last sync failed, or the
-- server refuses a change and did so again when it was asked once more. And with
-- how far back all of its mail is here, as long as there is older mail to come,
-- and how much older spam and deleted mail stays on the server.
CREATE VIEW accounts_now AS
  SELECT id, position, email, name, label, color, signature, aliases, agent_level, notify, signs_in, server, synced_at,
    coalesce(error, (SELECT w.error FROM wants w WHERE w.tries > 1
      AND (SELECT account_id FROM messages WHERE id = w.message_id) = accounts.id LIMIT 1)) AS error,
    (SELECT max(date) FROM (
      SELECT max(date) AS date FROM messages WHERE account_id = accounts.id AND lacking
      UNION ALL
      SELECT (SELECT m.date FROM locations l JOIN messages m ON m.id = l.message_id
        WHERE l.mailbox_id = b.id ORDER BY l.uid LIMIT 1)
      FROM mailboxes b WHERE b.account_id = accounts.id AND b.older > 0 AND b.role NOT IN ('spam', 'trash')
    )) AS reaches,
    coalesce((SELECT sum(older) FROM mailboxes WHERE account_id = accounts.id AND role = 'spam' AND emptied IS NULL),
      older_spam) AS older_spam,
    coalesce((SELECT sum(older) FROM mailboxes WHERE account_id = accounts.id AND role = 'trash' AND emptied IS NULL),
      older_trash) AS older_trash,
    folders, labels, refused
  FROM accounts;

CREATE TABLE attachments (
  id TEXT PRIMARY KEY,
  message_id TEXT NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  name TEXT NOT NULL,
  mime TEXT NOT NULL,
  -- null until all of it was seen once
  size INTEGER,
  inline INTEGER NOT NULL,
  content_id TEXT,
  -- whether the file is on this machine
  here INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX attachments_by_message ON attachments (message_id);

CREATE TABLE people (
  -- or only `@` and a domain: that is there as long as everybody at it is
  -- blocked, and so is whoever writes from there for the first time
  address TEXT PRIMARY KEY,
  name TEXT NOT NULL DEFAULT '',
  received INTEGER NOT NULL DEFAULT 0,
  sent INTEGER NOT NULL DEFAULT 0,
  last_at INTEGER NOT NULL DEFAULT 0,
  standing TEXT NOT NULL DEFAULT 'new',
  -- set when the user says what this sender is
  kind TEXT
) STRICT, WITHOUT ROWID;

-- Whom the user has written to from each account. That is whom an agent may
-- write to from there without asking.
CREATE TABLE written_to (
  account_id TEXT NOT NULL REFERENCES accounts ON DELETE CASCADE,
  address TEXT NOT NULL,
  PRIMARY KEY (account_id, address)
) STRICT, WITHOUT ROWID;

CREATE TABLE drafts (
  id TEXT PRIMARY KEY,
  -- the command that last changed it
  version TEXT NOT NULL,
  account_id TEXT NOT NULL REFERENCES accounts ON DELETE CASCADE,
  kind TEXT NOT NULL,
  thread_id TEXT REFERENCES threads ON DELETE SET NULL,
  message_id TEXT REFERENCES messages (id) ON DELETE SET NULL,
  from_address TEXT NOT NULL,
  recipients TEXT NOT NULL,
  subject TEXT NOT NULL,
  body TEXT NOT NULL,
  files TEXT NOT NULL,
  -- the signature that was picked for it, or nothing if it is to have none. Null
  -- as long as it is up to the account
  signature TEXT,
  -- the Message-IDs of what it answers, if that is no message here that it can
  -- quote: a draft from another mail program has its quote among its words
  refs TEXT NOT NULL DEFAULT '[]',
  -- what it says to the meeting that the letter it answers asks the user to
  answer TEXT,
  state TEXT NOT NULL,
  -- when the user wants it to leave, and, once there was no connection then,
  -- when to look for one again
  send_at INTEGER,
  try_at INTEGER,
  -- when its conversation comes back to the inbox if nobody has answered
  remind_at INTEGER,
  agent TEXT,
  reason TEXT,
  feedback TEXT,
  error TEXT,
  -- the Message-ID that it went out with, once it has
  rfc_id TEXT,
  updated_at INTEGER NOT NULL
) STRICT;
CREATE INDEX drafts_by_version ON drafts (version);
CREATE INDEX drafts_by_thread ON drafts (thread_id);
CREATE INDEX drafts_by_message ON drafts (message_id);

-- The drafts that lie at the mail services as well, for other mail programs. One
-- that has changed or gone here has a row for as long as its copy is there.
CREATE TABLE copies (
  id INTEGER PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES accounts ON DELETE CASCADE,
  draft_id TEXT NOT NULL,
  -- the one that it is a copy of
  version TEXT NOT NULL,
  rfc_id TEXT NOT NULL,
  -- where it is. No mailbox means that this is not known, or no longer
  mailbox_id INTEGER REFERENCES mailboxes ON DELETE SET NULL,
  uid INTEGER,
  UNIQUE (mailbox_id, uid)
) STRICT;
CREATE INDEX copies_by_draft ON copies (draft_id);

CREATE TABLE activity (
  row INTEGER PRIMARY KEY,
  id TEXT NOT NULL UNIQUE,
  batch TEXT NOT NULL,
  at INTEGER NOT NULL,
  agent TEXT,
  verb TEXT NOT NULL,
  thread_id TEXT,
  draft_id TEXT,
  draft_kind TEXT,
  address TEXT,
  folder TEXT,
  subject TEXT NOT NULL,
  who TEXT NOT NULL,
  reason TEXT,
  before TEXT,
  after TEXT,
  undone INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX activity_by_time ON activity (at);
CREATE INDEX activity_by_batch ON activity (batch);
CREATE INDEX activity_by_thread ON activity (thread_id);

CREATE TABLE agents (
  name TEXT PRIMARY KEY,
  level TEXT NOT NULL,
  first_seen INTEGER NOT NULL,
  last_seen INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE settings (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
) STRICT, WITHOUT ROWID;

-- What letters are found by. Its rowids are the messages'. A word is looked for
-- while it is being typed, and its first two letters begin a great many.
CREATE VIRTUAL TABLE search USING fts5 (
  subject, sender, recipients, files, body,
  content = '', contentless_delete = 1, prefix = '2', tokenize = 'unicode61 remove_diacritics 2'
);
