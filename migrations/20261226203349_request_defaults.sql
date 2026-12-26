-- Create "request_defaults" table
CREATE TABLE `request_defaults` (
  `user_id` text NOT NULL,
  `preferences` text NOT NULL,
  PRIMARY KEY (`user_id`)
);
