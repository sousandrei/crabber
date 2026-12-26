-- Create "retention_overrides" table
CREATE TABLE `retention_overrides` (
  `title_id` text NOT NULL,
  `policy` text NOT NULL,
  PRIMARY KEY (`title_id`),
  CONSTRAINT `0` FOREIGN KEY (`title_id`) REFERENCES `titles` (`id`) ON UPDATE NO ACTION ON DELETE CASCADE,
  CHECK (policy IN ('keep_everything','balanced','save_space'))
);
-- Create "retention_units" table
CREATE TABLE `retention_units` (
  `title_id` text NOT NULL,
  `torrent_id` text NULL,
  `nzb_id` text NULL,
  `completed_at` integer NOT NULL DEFAULT (unixepoch()),
  `expires_at` integer NULL,
  PRIMARY KEY (`title_id`),
  CONSTRAINT `0` FOREIGN KEY (`nzb_id`) REFERENCES `nzb_jobs` (`id`) ON UPDATE NO ACTION ON DELETE CASCADE,
  CONSTRAINT `1` FOREIGN KEY (`torrent_id`) REFERENCES `torrent_jobs` (`id`) ON UPDATE NO ACTION ON DELETE CASCADE,
  CONSTRAINT `2` FOREIGN KEY (`title_id`) REFERENCES `acquisition_titles` (`title_id`) ON UPDATE NO ACTION ON DELETE CASCADE,
  CHECK ((torrent_id IS NULL) <> (nzb_id IS NULL))
);
-- Create index "retention_by_torrent" to table: "retention_units"
CREATE INDEX `retention_by_torrent` ON `retention_units` (`torrent_id`);
-- Create index "retention_by_nzb" to table: "retention_units"
CREATE INDEX `retention_by_nzb` ON `retention_units` (`nzb_id`);
