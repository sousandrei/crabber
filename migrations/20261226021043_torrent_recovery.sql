-- Create "torrent_recovery" table
CREATE TABLE `torrent_recovery` (
  `job_id` text NOT NULL,
  `remaining` integer NOT NULL,
  `idle_seconds` integer NOT NULL,
  `recovered_at` integer NULL,
  `retry_at` integer NULL,
  `attempts` integer NOT NULL,
  PRIMARY KEY (`job_id`),
  CONSTRAINT `0` FOREIGN KEY (`job_id`) REFERENCES `torrent_jobs` (`id`) ON UPDATE NO ACTION ON DELETE CASCADE,
  CHECK (remaining >= 0),
  CHECK (idle_seconds >= 0),
  CHECK (recovered_at >= 0),
  CHECK (retry_at >= 0),
  CHECK (attempts >= 0)
);
