-- Server deletes and clears, kept for a while because a message can arrive after them
CREATE TABLE sequence_events (
    subscription_id TEXT NOT NULL,
    sequence_id TEXT NOT NULL,
    event TEXT NOT NULL,
    time INTEGER NOT NULL,
    PRIMARY KEY (subscription_id, sequence_id, event),
    FOREIGN KEY (subscription_id) REFERENCES subscriptions(id) ON DELETE CASCADE
);
