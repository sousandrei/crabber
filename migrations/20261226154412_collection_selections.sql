-- Create "collection_selections" table
CREATE TABLE `collection_selections` (
  `collection_id` text NOT NULL,
  `series_id` text NOT NULL,
  `requested_by` text NOT NULL,
  `preferences` text NOT NULL,
  PRIMARY KEY (`collection_id`),
  CONSTRAINT `0` FOREIGN KEY (`series_id`) REFERENCES `titles` (`id`) ON UPDATE NO ACTION ON DELETE CASCADE,
  CONSTRAINT `1` FOREIGN KEY (`collection_id`) REFERENCES `titles` (`id`) ON UPDATE NO ACTION ON DELETE CASCADE
);
-- Create index "selections_by_series" to table: "collection_selections"
CREATE INDEX `selections_by_series` ON `collection_selections` (`series_id`);
