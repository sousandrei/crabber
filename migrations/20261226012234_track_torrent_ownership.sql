-- Create "torrent_jobs" table
CREATE TABLE `torrent_jobs` (
  `hash` text NOT NULL,
  `id` text NOT NULL,
  `stage` text NOT NULL,
  `incomplete` text NOT NULL,
  `completed` text NOT NULL,
  PRIMARY KEY (`hash`),
  CHECK (length(hash) = 40 AND hash NOT GLOB '*[^0-9a-f]*'),
  CHECK (stage IN ('pending', 'stopped', 'managed'))
);
-- Create index "torrent_jobs_id" to table: "torrent_jobs"
CREATE UNIQUE INDEX `torrent_jobs_id` ON `torrent_jobs` (`id`);
-- Create index "torrent_jobs_incomplete" to table: "torrent_jobs"
CREATE UNIQUE INDEX `torrent_jobs_incomplete` ON `torrent_jobs` (`incomplete`);
-- Create "torrent_files" table
CREATE TABLE `torrent_files` (
  `hash` text NOT NULL,
  `file_index` integer NOT NULL,
  `path` text NOT NULL,
  `bytes` integer NOT NULL,
  `title_id` text NULL,
  PRIMARY KEY (`hash`, `file_index`),
  CONSTRAINT `0` FOREIGN KEY (`title_id`) REFERENCES `titles` (`id`) ON UPDATE NO ACTION ON DELETE NO ACTION,
  CONSTRAINT `1` FOREIGN KEY (`hash`) REFERENCES `torrent_jobs` (`hash`) ON UPDATE NO ACTION ON DELETE CASCADE,
  CHECK (file_index >= 0),
  CHECK (bytes >= 0)
);
-- Create index "torrent_files_hash_title_id" to table: "torrent_files"
CREATE UNIQUE INDEX `torrent_files_hash_title_id` ON `torrent_files` (`hash`, `title_id`);
-- Create index "torrent_files_by_title" to table: "torrent_files"
CREATE INDEX `torrent_files_by_title` ON `torrent_files` (`title_id`);
