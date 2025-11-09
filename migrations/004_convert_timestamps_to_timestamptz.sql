-- Convert TIMESTAMP columns to TIMESTAMPTZ to match Rust DateTime<Utc> type
-- This explicitly treats existing TIMESTAMP values as UTC when converting
ALTER TABLE users ALTER COLUMN created_at TYPE TIMESTAMPTZ USING (created_at AT TIME ZONE 'UTC');
ALTER TABLE documents ALTER COLUMN created_at TYPE TIMESTAMPTZ USING (created_at AT TIME ZONE 'UTC');

