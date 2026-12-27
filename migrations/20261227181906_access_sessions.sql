-- Create "access_session" table
CREATE TABLE `access_session` (
  `digest` blob NOT NULL,
  `encrypted_identity` blob NOT NULL,
  `expires_at` integer NOT NULL,
  PRIMARY KEY (`digest`)
) STRICT;
-- Create index "access_session_expiry" to table: "access_session"
CREATE INDEX `access_session_expiry` ON `access_session` (`expires_at`);
