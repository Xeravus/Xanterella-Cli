CREATE TABLE packages_with_url (
    id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
    name TEXT NOT NULL UNIQUE,
    url TEXT NOT NULL,
    flake BOOLEAN NOT NULL DEFAULT 1,
    hash TEXT,
    follows TEXT NOT NULL DEFAULT '[]'
);

INSERT INTO packages_with_url (id, name, url, flake, hash, follows)
SELECT id, name, url, flake, hash, follows FROM packages;

-- Keep previously issued IDs reserved, including those of deleted packages.
UPDATE sqlite_sequence
SET seq = MAX(seq, COALESCE((SELECT seq FROM sqlite_sequence WHERE name = 'packages'), 0))
WHERE name = 'packages_with_url';

DROP TABLE packages;
ALTER TABLE packages_with_url RENAME TO packages;
