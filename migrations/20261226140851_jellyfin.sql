-- Create "jellyfin_server" table
CREATE TABLE `jellyfin_server` (
  `id` integer NULL,
  `server_id` text NOT NULL,
  `encrypted_key` blob NULL,
  PRIMARY KEY (`id`),
  CHECK (id = 1)
);
-- Create "jellyfin_items" table
CREATE TABLE `jellyfin_items` (
  `title_id` text NOT NULL,
  `item_id` text NOT NULL,
  PRIMARY KEY (`title_id`),
  CONSTRAINT `0` FOREIGN KEY (`title_id`) REFERENCES `titles` (`id`) ON UPDATE NO ACTION ON DELETE CASCADE
);
-- Create index "jellyfin_by_item" to table: "jellyfin_items"
CREATE INDEX `jellyfin_by_item` ON `jellyfin_items` (`item_id`);
