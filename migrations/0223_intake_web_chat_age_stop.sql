-- intake (T901, D-6047, D-6325)
-- INT-038: a session-scoped bar, never the age or its words.
ALTER TABLE intake.web_chat_session ADD COLUMN age_stopped boolean NOT NULL DEFAULT false;
