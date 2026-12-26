-- Add column "requested_by" to table: "acquisition_titles"
ALTER TABLE `acquisition_titles` ADD COLUMN `requested_by` text NULL;
