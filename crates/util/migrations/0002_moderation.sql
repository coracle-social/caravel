ALTER TABLE relay ADD COLUMN whitelisted BOOLEAN NOT NULL DEFAULT false;

CREATE TABLE queued_event (
  relay_id TEXT NOT NULL,
  event_id BYTEA NOT NULL,
  seen_at BIGINT NOT NULL,
  PRIMARY KEY (relay_id, event_id),
  FOREIGN KEY (relay_id, event_id) REFERENCES event (relay_id, id) ON DELETE CASCADE ON UPDATE CASCADE
);

-- Unmoderated, which pages back through the queue newest first, so a page reads only the queued events it shows rather than the whole queue.
CREATE INDEX queued_event_seen_idx ON queued_event (seen_at DESC);

CREATE TABLE queued_blob (
  relay_id TEXT NOT NULL,
  blob_sha256 TEXT NOT NULL,
  PRIMARY KEY (relay_id, blob_sha256),
  FOREIGN KEY (relay_id, blob_sha256) REFERENCES blob (relay_id, sha256) ON DELETE CASCADE
);
