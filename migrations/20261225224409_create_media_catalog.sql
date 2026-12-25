-- Create "titles" table
CREATE TABLE `titles` (
  `id` text NOT NULL,
  `kind` text NOT NULL,
  `audience` text NOT NULL,
  `anime` boolean NOT NULL,
  PRIMARY KEY (`id`),
  CHECK (kind IN ('movie', 'episode', 'special', 'scene', 'series', 'season', 'movie_franchise', 'specials')),
  CHECK (audience IN ('general', 'adult', 'unknown'))
);
-- Create "title_metadata" table
CREATE TABLE `title_metadata` (
  `title_id` text NOT NULL,
  `title` text NOT NULL,
  `original_title` text NULL,
  `original_language` text NULL,
  `synopsis` text NULL,
  `year` integer NULL,
  `runtime_seconds` integer NULL,
  `rating` real NULL,
  `poster` text NULL,
  `background` text NULL,
  `theatrical` date NULL,
  `digital` date NULL,
  `physical` date NULL,
  `aired` date NULL,
  PRIMARY KEY (`title_id`),
  CONSTRAINT `0` FOREIGN KEY (`title_id`) REFERENCES `titles` (`id`) ON UPDATE NO ACTION ON DELETE CASCADE,
  CHECK (runtime_seconds BETWEEN 0 AND 4294967295)
);
-- Create "external_ids" table
CREATE TABLE `external_ids` (
  `title_id` text NOT NULL,
  `system` text NOT NULL,
  `value` text NOT NULL,
  PRIMARY KEY (`title_id`, `system`, `value`),
  CONSTRAINT `0` FOREIGN KEY (`title_id`) REFERENCES `titles` (`id`) ON UPDATE NO ACTION ON DELETE CASCADE,
  CHECK (length(trim(system)) > 0),
  CHECK (length(trim(value)) > 0)
);
-- Create index "external_ids_lookup" to table: "external_ids"
CREATE INDEX `external_ids_lookup` ON `external_ids` (`system`, `value`, `title_id`);
-- Create "memberships" table
CREATE TABLE `memberships` (
  `parent_id` text NOT NULL,
  `member_id` text NOT NULL,
  `position` integer NULL,
  PRIMARY KEY (`parent_id`, `member_id`),
  CONSTRAINT `0` FOREIGN KEY (`member_id`) REFERENCES `titles` (`id`) ON UPDATE NO ACTION ON DELETE CASCADE,
  CONSTRAINT `1` FOREIGN KEY (`parent_id`) REFERENCES `titles` (`id`) ON UPDATE NO ACTION ON DELETE CASCADE,
  CHECK (position BETWEEN 0 AND 4294967295),
  CHECK (parent_id <> member_id)
);
-- Create index "memberships_order" to table: "memberships"
CREATE INDEX `memberships_order` ON `memberships` (`parent_id`, `position`, `member_id`);
-- Create index "memberships_by_member" to table: "memberships"
CREATE INDEX `memberships_by_member` ON `memberships` (`member_id`);
