CREATE TABLE IF NOT EXISTS access_keys(
 id text PRIMARY KEY, label text NOT NULL, token text UNIQUE NOT NULL, rights jsonb NOT NULL,
 otp text NOT NULL DEFAULT '', revoked boolean NOT NULL DEFAULT false, last_step bigint NOT NULL DEFAULT 0);
ALTER TABLE access_keys ADD COLUMN IF NOT EXISTS key_only boolean NOT NULL DEFAULT false;
CREATE TABLE IF NOT EXISTS devices(
 member text REFERENCES access_keys(id), device text, seen bigint NOT NULL, blocked boolean NOT NULL DEFAULT false,
 PRIMARY KEY(member,device));
CREATE TABLE IF NOT EXISTS sessions(
 token text PRIMARY KEY, member text REFERENCES access_keys(id), expires bigint NOT NULL);
CREATE TABLE IF NOT EXISTS records(
 member text REFERENCES access_keys(id), id text, revision bigint NOT NULL, body text NOT NULL, PRIMARY KEY(member,id));
CREATE TABLE IF NOT EXISTS hosts(id text PRIMARY KEY,label text NOT NULL,folder text NOT NULL,secret text NOT NULL,monitor jsonb NOT NULL);
CREATE TABLE IF NOT EXISTS settings(id text PRIMARY KEY,body text NOT NULL);
CREATE TABLE IF NOT EXISTS activity(id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,at bigint NOT NULL,actor text NOT NULL,action text NOT NULL,resource text NOT NULL);
CREATE TABLE IF NOT EXISTS incidents(id text PRIMARY KEY,at bigint NOT NULL,host text NOT NULL,kind text NOT NULL,state text NOT NULL,service text NOT NULL DEFAULT '',action text NOT NULL DEFAULT '',revision text NOT NULL DEFAULT '',expires bigint NOT NULL DEFAULT 0,report text NOT NULL DEFAULT '',approver text NOT NULL DEFAULT '');
CREATE INDEX IF NOT EXISTS incident_search ON incidents(state,at);
ALTER TABLE incidents ADD COLUMN IF NOT EXISTS telegram_ref text;
CREATE UNIQUE INDEX IF NOT EXISTS incident_button ON incidents(telegram_ref) WHERE telegram_ref IS NOT NULL AND state='pending';
CREATE TABLE IF NOT EXISTS sources(host text,source text,cursor_data text NOT NULL,PRIMARY KEY(host,source));
CREATE TABLE IF NOT EXISTS archive(at bigint NOT NULL,host text NOT NULL,source text NOT NULL,body text NOT NULL) PARTITION BY RANGE(at);
CREATE INDEX IF NOT EXISTS archive_search ON archive(host,at DESC);
CREATE TABLE IF NOT EXISTS checks(host text PRIMARY KEY,due bigint NOT NULL,previous jsonb NOT NULL DEFAULT '{}');
