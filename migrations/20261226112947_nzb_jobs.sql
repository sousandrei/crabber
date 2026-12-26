-- Create "nzb_jobs" table
CREATE TABLE `nzb_jobs` (
  `id` text NOT NULL,
  `client_id` text NULL,
  `state` text NOT NULL,
  `removing` integer NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  CHECK (removing IN (0,1))
);
-- Create index "nzb_jobs_client_id" to table: "nzb_jobs"
CREATE UNIQUE INDEX `nzb_jobs_client_id` ON `nzb_jobs` (`client_id`);
-- Create "nzb_titles" table
CREATE TABLE `nzb_titles` (
  `job_id` text NOT NULL,
  `title_id` text NOT NULL,
  `season` integer NULL,
  `episode` integer NULL,
  `output` text NULL,
  `stamp` text NULL,
  PRIMARY KEY (`job_id`, `title_id`),
  CONSTRAINT `0` FOREIGN KEY (`title_id`) REFERENCES `titles` (`id`) ON UPDATE NO ACTION ON DELETE NO ACTION,
  CONSTRAINT `1` FOREIGN KEY (`job_id`) REFERENCES `nzb_jobs` (`id`) ON UPDATE NO ACTION ON DELETE CASCADE,
  CHECK ((season IS NULL) = (episode IS NULL)),
  CHECK ((output IS NULL) = (stamp IS NULL))
);
-- Create index "nzb_titles_title_id" to table: "nzb_titles"
CREATE UNIQUE INDEX `nzb_titles_title_id` ON `nzb_titles` (`title_id`);
-- Create index "nzb_titles_output" to table: "nzb_titles"
CREATE UNIQUE INDEX `nzb_titles_output` ON `nzb_titles` (`output`);
