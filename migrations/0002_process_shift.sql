-- Shift window a process runs in (morning/general/evening). NULL means any shift can cover it.
ALTER TABLE processes ADD COLUMN shift TEXT;
