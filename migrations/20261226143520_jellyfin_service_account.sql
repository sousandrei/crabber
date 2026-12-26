-- Disable the enforcement of foreign-keys constraints
PRAGMA foreign_keys = off;
-- Create "new_jellyfin_server" table
CREATE TABLE `new_jellyfin_server` (
  `id` integer NULL,
  `server_id` text NOT NULL,
  `encrypted_account` blob NULL,
  PRIMARY KEY (`id`),
  CHECK (id = 1)
);
-- Copy rows from old table "jellyfin_server" to new temporary table "new_jellyfin_server"
INSERT INTO `new_jellyfin_server` (`id`, `server_id`) SELECT `id`, `server_id` FROM `jellyfin_server`;
-- Drop "jellyfin_server" table after copying rows
DROP TABLE `jellyfin_server`;
-- Rename temporary table "new_jellyfin_server" to "jellyfin_server"
ALTER TABLE `new_jellyfin_server` RENAME TO `jellyfin_server`;
-- Enable back the enforcement of foreign-keys constraints
PRAGMA foreign_keys = on;
