<h1 align="center">Deidentification Utility Diff</h1>

<p align="center">Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge" alt="license Apache-2.0">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge" alt="language Rust">
  <img src="https://img.shields.io/badge/version-0.1.0-blue?style=for-the-badge" alt="version 0.1.0">
</p>

<p align="center"><strong>Says whether the structure of your tables survived de-identification.</strong></p>

---

## The problem

De-identification means removing or masking personal details from data. If customer `1042` becomes `X9` in one table and `Q3` in another, no order matches any customer: rows are lost in the join, a model trained on the data quietly gets worse, and privacy is no better for it.

`deidentification_utility_diff` compares the original tables with the masked copies and checks, against tolerances you declare:

| Check | Finding |
|---|---|
| Every original key maps to exactly one masked key, and back, across tables | `key_split`, `key_collision`, `key_null_changed`, `key_frequency_changed` |
| Foreign keys still find their parent row, and joins yield as many rows | `orphans_created`, `join_row_count_changed` |
| Row counts, distinct counts and null rates | `row_count_changed`, `distinct_count_changed`, `null_rate_changed` |
| Number and date ranges, column kinds, missing columns | `range_changed`, `column_kind_changed`, `column_removed` |

It works on counts and sets of values, with no model. Reports hold names, counts and ratios, **never cell values**. Column names are printed, so give every CSV file a header row.

It does **not** mask data, measure privacy risk, or prove anonymity. A masking that changes nothing passes every check here.

## Build and use

```
cargo build --release
cargo test

deidentification_utility_diff check --original customers=customers.csv --original orders=orders.csv \
  --masked customers=customers_masked.csv --masked orders=orders_masked.csv \
  --keys keys.json --policy tolerances.json
deidentification_utility_diff orphans --masked orders_masked.csv --parent customers_masked.csv --key customer_id
deidentification_utility_diff summary --original original.csv --masked masked.csv
```

A location without `name=` is the table called `main`. Inputs are `.csv`, `.jsonl` or `.ndjson`; reports are JSON, or text with `--output_format text`.

`keys.json`:

```json
{"schema_version": 1,
 "tables": {"orders": {"row_pairing": {"column": "order_id"}}},
 "key_domains": [{"name": "customer",
   "parent": {"table": "customers", "column": "customer_id"},
   "children": [{"table": "orders", "column": "customer_id"}]}]}
```

`row_pairing` says which masked row came from which original row: `row_position` (the default), an unchanged identifying column, or `none`. Without pairing, a wrong mapping that keeps every count cannot be seen.

`tolerances.json` (anything not declared is zero):

```json
{"schema_version": 1,
 "columns": {"customers.name": {"maximum_distinct_count_change_ratio": 0.05},
             "customers.birth_date": {"allow_kind_change": true}},
 "keys": {"maximum_new_orphan_rows": 0}}
```

Exit codes: `0` within tolerance, `1` structure lost, `2` configuration or schema error, `3` unreadable input, `4` internal error.

## Cloud storage (optional)

`cargo build --release --features cloud_storage` adds `gs://`, `s3://` and `abfss://` locations, using each platform's standard environment variables. It was tested **only against local look-alikes**, never a real cloud:

| Platform | Read | Write | Look-alike |
|---|---|---|---|
| Local files | tested | tested | none needed |
| Amazon S3 | tested | tested | moto |
| Azure | tested | tested | Azurite |
| Google Cloud Storage | tested | not tested | fake-gcs-server |

Emulator tests run with `EMULATOR_TESTS=1 cargo test --all-features`.

## Status

Version 0.1.0 is built. `cargo test` runs 34 tests and `cargo test --all-features` runs 40, all passing, on one Linux machine. macOS and Windows are untested. There is no web service and no library for other languages yet. See [Completion](docs/6_Completion_v2.txt).

## Documents

| Document | What it holds |
|---|---|
| [Definition](docs/1_Definition_v1.txt) | what it is, what it is not, prior art |
| [Specification](docs/2_Specification_v2.txt) | requirements |
| [Pseudocode](docs/3_Pseudocode_v1.txt) | algorithms in English Readable Code |
| [Architecture](docs/4_Architecture_v2.txt) | design |
| [Refinement](docs/5_Refinement_v2.txt) | tests and risks |
| [Completion](docs/6_Completion_v2.txt) | honest status |
| [Demonstration](docs/7_Demonstration_v2.txt) | how to see it work |
| [Paper](paper/deidentification_utility_diff_paper_v1.txt) | the announcing paper |

Rules of the family: [CONSTITUTION.md](CONSTITUTION.md). License: [Apache-2.0](LICENSE).
