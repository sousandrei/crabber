-- Add column "pack_plan" to table: "nzb_jobs"
ALTER TABLE `nzb_jobs` ADD COLUMN `pack_plan` text NULL;
-- Add column "retired_title" to table: "nzb_jobs"
ALTER TABLE `nzb_jobs` ADD COLUMN `retired_title` text NULL;
