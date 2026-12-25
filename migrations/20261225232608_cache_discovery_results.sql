-- Create "discovery_cache" table
CREATE TABLE `discovery_cache` (
  `scope` text NOT NULL,
  `refreshed_at` integer NOT NULL,
  `results` text NOT NULL,
  PRIMARY KEY (`scope`)
);
