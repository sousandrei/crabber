-- Add column "stamp" to table: "torrent_files"
ALTER TABLE `torrent_files` ADD COLUMN `stamp` text NULL;
-- Create "wanted_media" table
CREATE TABLE `wanted_media` (
  `title_id` text NOT NULL,
  PRIMARY KEY (`title_id`),
  CONSTRAINT `0` FOREIGN KEY (`title_id`) REFERENCES `titles` (`id`) ON UPDATE NO ACTION ON DELETE NO ACTION
);
-- Create "torrent_removals" table
CREATE TABLE `torrent_removals` (
  `job_id` text NOT NULL,
  PRIMARY KEY (`job_id`),
  CONSTRAINT `0` FOREIGN KEY (`job_id`) REFERENCES `torrent_jobs` (`id`) ON UPDATE NO ACTION ON DELETE CASCADE
);
