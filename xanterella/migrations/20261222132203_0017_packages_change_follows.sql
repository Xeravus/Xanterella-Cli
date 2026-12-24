ALTER TABLE packages ADD COLUMN url_new TEXT;
ALTER TABLE packages ADD COLUMN flake_new BOOLEAN NOT NULL DEFAULT 1;
ALTER TABLE packages ADD COLUMN follows_new TEXT NOT NULL DEFAULT '[]';

UPDATE packages
SET url_new = url,
    flake_new = flake,
    follows_new = COALESCE(follows, '[]');

ALTER TABLE packages DROP COLUMN url;
ALTER TABLE packages DROP COLUMN flake;
ALTER TABLE packages DROP COLUMN follows;
ALTER TABLE packages RENAME COLUMN url_new TO url;
ALTER TABLE packages RENAME COLUMN flake_new TO flake;
ALTER TABLE packages RENAME COLUMN follows_new TO follows;

-- Rows from 0011 had only an ID and a name; use the new column defaults.
INSERT INTO packages (id, name) SELECT id, name FROM packages_before_url;
DROP TABLE packages_before_url;
