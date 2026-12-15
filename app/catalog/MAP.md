# `askhava-catalog` file map

Generated on 2026-12-15 from each file's first `//!` sentence at `main` 77b0d43. Files added since may be missing: `ls src/` is the truth.

- `src/api.rs`: The public face of `askhava-catalog`: everything other crates may call.
- `src/category_list.rs`: The list of every stored category with its plural display name, and the kinds not offered, for the site's services and coverage pages.
- `src/lib.rs`: Catalog (`askhava-catalog`, layer 2): categories, job types, license rules, fee rules and the category switches, and the carrier-restricted word list.
- `src/loader.rs`: Reads and checks `docs/catalog/categories.yaml` before anything is stored.
- `src/markets.rs`: Markets as reviewed data and job locations by ZIP centroid.
- `src/models.rs`: The records `catalog` keeps and reads: the file's shape, the stored category and the errors.
- `src/photo_asks.rs`: The English wording of each question set's photo asks, read from the set's `kb_trade` file.
- `src/question_bank.rs`: Reads and checks `docs/catalog/question_bank.yaml`, each category's versioned intake question set.
- `src/restricted_words.rs`: The carrier-restricted content list.
- `src/service.rs`: Storing the catalog and switching categories.
- `src/tests/`: in-crate tests (5 files).
- `data/`: 1 file.
