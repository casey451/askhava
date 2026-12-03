-- licensing (T957): D-6333, LIC-035: preserve the full state-record class, including subclasses.
-- Existing records, the nonblank check, and the unique key remain unchanged.
ALTER TABLE licensing.agency_record
    DROP CONSTRAINT agency_record_class_code_check,
    ADD CONSTRAINT agency_record_class_code_check
        CHECK (btrim(class_code) <> '' AND length(class_code) <= 128);
