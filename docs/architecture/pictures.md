# Four pictures of Laftly

For a person new to the project. Each picture names the file it is drawn from; if they disagree, that file is right.

## 1. The system

From `docs/architecture.md` section 1.

```mermaid
flowchart LR
    H[Homeowner] -->|texts, web chat, quote page| W[Web program]
    B[Business] -->|email links, portal| W
    O[Owner] -->|owner portal| W
    W <--> D[("PostgreSQL: one schema per module")]
    K[Worker program: timers, texts, emails] <--> D
    W --> A[Adapters]
    K --> A
    A --> T[Twilio: texts and calls]
    A --> S[Stripe: payments]
    A --> R[Resend: email]
    A --> C[Claude: reads scrubbed text only]
    A --> X[Lob letters, license lists, photo storage]
```

Both programs are built from the same modules. In local runs and tests, `stand_ins/` plays every outside service.

## 2. The modules

From `kit/layers.json`, which a test enforces. A module may use only modules below it, and only those `kit/layers.json` lists for it.

```mermaid
flowchart TB
    L10["server: the web and worker programs, joining everything"]
    L9["recovery · portals · site"]
    L8["intake: the conversation"]
    L7["picks: choosing, confirming, connecting"]
    L6["calls · quotes"]
    L5["businesses · jobs"]
    L4["ai · messaging · payments · licensing"]
    L3["catalog · privacy"]
    L2["ops · adapters"]
    L1["core: settings, clock, IDs, task queue"]
    L10 --> L9 --> L8 --> L7 --> L6 --> L5 --> L4 --> L3 --> L2 --> L1
```

A lower module that needs something done higher up queues a task, and the worker runs it. `app/server/src/registry.rs` says which module handles each kind.

## 3. From request to payment

From `docs/architecture.md` section 6 and the module guides. The usual path only; that section lists every other way a job can end.

```mermaid
sequenceDiagram
    actor H as Homeowner
    participant I as intake
    participant Q as quotes
    actor B as Businesses
    participant P as picks
    participant M as payments
    H->>I: Says what is needed, by text or web chat
    Note over I: Emergency words are checked first.<br/>Contact details go to the vault (privacy).
    I->>H: ZIP code, job questions, a summary to approve
    I->>Q: Approved request (job status: Open)
    Q->>B: Job card, with no name, phone or address
    B->>Q: Quotes (Quotes ready)
    Q->>H: Private page comparing the quotes
    H->>P: Picks one (Awaiting confirm)
    P->>B: You were picked
    B->>P: Confirms (Payment pending)
    P->>M: Introduction fee by job size, or a free first win
    M-->>P: Paid or free
    P->>B: First name and job address (Connected)
    Note over H,B: They talk through a masked number,<br/>or by email if the homeowner chose that.
```

## 4. Who owns which data

From `migrations/`. Each module has a schema of its own name; these are its main tables; `docs/architecture/03-tables.md` lists all of them. Other modules ask the owner through its `api.rs` instead of reading its tables.

```mermaid
flowchart LR
    subgraph People
        privacy["privacy (encrypted): contact, message_body, photo"]
        businesses["businesses: business, team_member, town, capability"]
        licensing["licensing: license_check, business_license"]
        portals["portals: session, login_link, security_event"]
    end
    subgraph Job["A job"]
        intake["intake: conversation, consent_record, request_job"]
        jobs["jobs: job, status_history, job_facts"]
        quotes["quotes: job_card, quote"]
        picks["picks: pick, release"]
    end
    subgraph Money
        payments["payments: ledger_entry, charge_attempt, refund, dispute"]
    end
    subgraph Contact["Messages and calls"]
        messaging["messaging: inbox, outbox, email_outbox, suppression"]
        calls["calls: number_pool, call_log"]
    end
    subgraph Running["Running the service"]
        core["core: task, rate_limit"]
        ops["ops: alert, audit_log, pause_switch"]
        catalog["catalog: category, job_type, market"]
        ai["ai: reading, call_budget"]
        recovery["recovery: backup_check, restore_drill"]
    end
```

`site`, `adapters` and `server` have no tables.
