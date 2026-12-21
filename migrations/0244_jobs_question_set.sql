-- jobs (T1004): OPS-040, L-0381. First set selected for the job at intake step 8.
-- Filed under the writer of the selection, order.rs::bank_turn, whose question
-- selection and replay are scoped in kit/prompts/T1004.md:9,38,41. This repair
-- is separate from that task's proposed project-file migration (0242).
-- T434's report_facts reads the selection with T339's facts. Both reader and
-- facts tasks precede existing migrations, so cannot own this later file (D-491).
-- The category is the question bank's set ID. Facts may narrow later, while
-- conversation answers are cleared at close. No backfill from today's bank.
CREATE TABLE jobs.job_question_set (
    job_id uuid PRIMARY KEY REFERENCES jobs.job (id),
    category text NOT NULL CHECK (char_length(category) BETWEEN 1 AND 100),
    version bigint NOT NULL CHECK (version BETWEEN 1 AND 4_294_967_295)
);
REVOKE UPDATE, DELETE, TRUNCATE ON jobs.job_question_set FROM askhava_app;
