-- L-0293: simulate a failed ROC lookup only in this test's isolated database.
ALTER TABLE licensing.license_check RENAME TO unavailable_license_check;
