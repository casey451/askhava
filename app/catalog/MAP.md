# `laftly-catalog` file map

One line per source file: the first sentence of its header. If a file is missing here, `src/` is the truth.

- `src/api.rs`: The public face of `laftly-catalog`: everything other crates may call.
- `src/category_list.rs`: Lists every stored category with its plural name, for the site's services and coverage pages.
- `src/lib.rs`: What the service offers (`laftly-catalog`, layer 2): trades, license rules, fee rules and switches.
- `src/loader.rs`: Reads `docs/catalog/categories.yaml` and refuses a bad value before anything is stored.
- `src/markets.rs`: Reads the markets file: which towns and ZIP codes are served, and where they lie.
- `src/models.rs`: The records the catalog keeps: the shape of the file, a stored category and the errors.
- `src/photo_asks.rs`: The English wording of the photos each set of questions asks for.
- `src/question_bank.rs`: Reads `docs/catalog/question_bank.yaml`, the questions asked for each trade, and checks it.
- `src/restricted_words.rs`: The words that phone carriers restrict, in English and Spanish.
- `src/service.rs`: Stores the catalog in the database and switches categories on and off.
- `src/tests/`: unit tests (4 files).
- `data/`: 1 file.
