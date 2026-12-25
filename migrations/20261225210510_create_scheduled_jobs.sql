-- Create "scheduled_jobs" table
CREATE TABLE `scheduled_jobs` (
  `revision` integer NULL PRIMARY KEY AUTOINCREMENT,
  `kind` text NOT NULL,
  `scope` text NOT NULL,
  `scheduled_at` integer NOT NULL,
  `next_run` integer NOT NULL,
  `interval_seconds` integer NULL,
  `failures` integer NOT NULL DEFAULT 0,
  CHECK (interval_seconds > 0)
);
-- Create index "scheduled_jobs_kind_scope" to table: "scheduled_jobs"
CREATE UNIQUE INDEX `scheduled_jobs_kind_scope` ON `scheduled_jobs` (`kind`, `scope`);
-- Create index "scheduled_jobs_due" to table: "scheduled_jobs"
CREATE INDEX `scheduled_jobs_due` ON `scheduled_jobs` (`next_run`, `revision`);
