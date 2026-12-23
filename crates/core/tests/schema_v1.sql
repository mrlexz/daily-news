CREATE TABLE stories (
  source TEXT NOT NULL,
  external_id TEXT NOT NULL,
  story_key TEXT NOT NULL,
  title TEXT NOT NULL,
  url TEXT,
  discussion_url TEXT NOT NULL,
  author TEXT NOT NULL,
  points INTEGER NOT NULL,
  comments INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  first_seen_at INTEGER NOT NULL,
  PRIMARY KEY (source, external_id)
);
CREATE INDEX stories_created ON stories(created_at);
CREATE INDEX stories_key ON stories(story_key);
CREATE TABLE snapshots (
  source TEXT NOT NULL,
  external_id TEXT NOT NULL,
  at INTEGER NOT NULL,
  points INTEGER NOT NULL,
  PRIMARY KEY (source, external_id, at)
);
CREATE INDEX snapshots_at ON snapshots(at);
CREATE TABLE story_state (
  story_key TEXT PRIMARY KEY,
  read_at INTEGER,
  notified_at INTEGER
);
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
PRAGMA user_version = 1;
