-- Add column "is_primary" to table: "external_ids"
ALTER TABLE `external_ids` ADD COLUMN `is_primary` boolean NOT NULL DEFAULT FALSE;
