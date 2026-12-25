ALTER TABLE hosts
DROP COLUMN hardware_hash;

ALTER TABLE hosts
DROP COLUMN config_hash;

ALTER TABLE hosts
ADD hash TEXT;
