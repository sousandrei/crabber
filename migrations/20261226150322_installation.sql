-- Create "installation" table
CREATE TABLE `installation` (
  `id` integer NULL,
  `settings` blob NOT NULL,
  PRIMARY KEY (`id`),
  CHECK (id = 1)
);
