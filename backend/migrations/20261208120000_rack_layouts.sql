SET lock_timeout = '5s';
SET statement_timeout = '5s';

CREATE TABLE rack_layouts (
    site_id UUID PRIMARY KEY REFERENCES sites (id) ON DELETE CASCADE,
    revision BIGINT NOT NULL CHECK (revision > 0),
    racks JSONB NOT NULL
);
