CREATE TABLE places (id TEXT PRIMARY KEY, data TEXT NOT NULL CHECK(json_valid(data)), deleted INTEGER NOT NULL DEFAULT 0);
CREATE TABLE departures (id TEXT PRIMARY KEY, data TEXT NOT NULL CHECK(json_valid(data)), deleted INTEGER NOT NULL DEFAULT 0);
CREATE TABLE travel_estimates (id TEXT PRIMARY KEY, data TEXT NOT NULL CHECK(json_valid(data)), deleted INTEGER NOT NULL DEFAULT 0);
CREATE TABLE reminders (id TEXT PRIMARY KEY, data TEXT NOT NULL CHECK(json_valid(data)), deleted INTEGER NOT NULL DEFAULT 0);
CREATE UNIQUE INDEX single_home ON places(json_extract(data,'$.is_home')) WHERE deleted=0 AND json_extract(data,'$.is_home')=1;
CREATE UNIQUE INDEX route_mode ON travel_estimates(json_extract(data,'$.origin_place_id'),json_extract(data,'$.destination_place_id'),json_extract(data,'$.mode')) WHERE deleted=0;
CREATE INDEX active_reminders ON reminders(deleted);
