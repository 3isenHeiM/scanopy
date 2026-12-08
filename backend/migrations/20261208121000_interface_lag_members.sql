SET lock_timeout = '5s';
SET statement_timeout = '5s';

ALTER TABLE interfaces ADD COLUMN lag_member_indexes INTEGER[] NOT NULL DEFAULT '{}';
