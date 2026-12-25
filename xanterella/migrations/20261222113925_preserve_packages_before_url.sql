-- 0012 requires an empty table when adding its NOT NULL column.
-- Only move rows on databases that have not yet acquired that column.
CREATE TABLE packages_before_url (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL
);

INSERT INTO packages_before_url (id, name)
SELECT id, name FROM packages
WHERE NOT EXISTS (SELECT 1 FROM pragma_table_info('packages') WHERE name = 'url');

DELETE FROM packages WHERE id IN (SELECT id FROM packages_before_url);
