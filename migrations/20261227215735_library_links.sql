-- Create "library_links" table
CREATE TABLE `library_links` (
  `title_id` text NOT NULL,
  `relative_path` text NOT NULL,
  `identity` text NOT NULL,
  `source_stamp` text NOT NULL,
  PRIMARY KEY (`title_id`),
  CONSTRAINT `0` FOREIGN KEY (`title_id`) REFERENCES `titles` (`id`) ON UPDATE NO ACTION ON DELETE NO ACTION
);
-- Create index "library_links_relative_path" to table: "library_links"
CREATE UNIQUE INDEX `library_links_relative_path` ON `library_links` (`relative_path`);
