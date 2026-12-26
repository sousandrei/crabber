-- Add column "playback_guard" to table: "torrent_removals"
ALTER TABLE `torrent_removals` ADD COLUMN `playback_guard` text NULL;
-- Add column "playback_guard" to table: "nzb_jobs"
ALTER TABLE `nzb_jobs` ADD COLUMN `playback_guard` text NULL;
