-- Create "indexer_settings" table
CREATE TABLE `indexer_settings` (
  `id` text NOT NULL,
  `encrypted` blob NOT NULL,
  PRIMARY KEY (`id`)
);
-- Create "indexer_catalog" table
CREATE TABLE `indexer_catalog` (
  `id` integer NULL,
  `archive` blob NOT NULL,
  PRIMARY KEY (`id`),
  CHECK (id=1)
);
-- Create "acquisitions" table
CREATE TABLE `acquisitions` (
  `id` text NOT NULL,
  `request` text NOT NULL,
  `progress` text NOT NULL,
  `reserved` integer NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  CHECK (reserved >= 0)
);
-- Create "acquisition_titles" table
CREATE TABLE `acquisition_titles` (
  `title_id` text NOT NULL,
  `acquisition_id` text NOT NULL,
  PRIMARY KEY (`title_id`),
  CONSTRAINT `0` FOREIGN KEY (`acquisition_id`) REFERENCES `acquisitions` (`id`) ON UPDATE NO ACTION ON DELETE CASCADE,
  CONSTRAINT `1` FOREIGN KEY (`title_id`) REFERENCES `wanted_media` (`title_id`) ON UPDATE NO ACTION ON DELETE CASCADE
);
-- Create index "wanted_by_acquisition" to table: "acquisition_titles"
CREATE INDEX `wanted_by_acquisition` ON `acquisition_titles` (`acquisition_id`);
