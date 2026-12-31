//! Complete English translation of the offline operational guide.

use super::Chapter;

pub(super) const CHAPTERS_EN: &[Chapter] = &[
    Chapter {
        title: "1. What SaniKey-ng is for",
        body: r#"SaniKey-ng prepares a local consultation of the documents and information configured for each person. The generator works on source files and curated metadata, producing a browsable archive and a static web page. The consultation is designed to work without a network connection and without installing SaniKey-ng on the computer that opens the USB drive.

Building and distribution are separate activities. The build prepares artifacts in the local path configured for the person. In the «Export USB Linux» panel you can assemble and validate a multi-person image after completing the builds for enabled people. You then choose an existing directory on the Linux volume, check the filesystem and space information read from it, explicitly confirm the destination, and start copying and verification. The final summary distinguishes copied, reused and removed files and written bytes.

SaniKey-ng does not replace clinical assessment and does not turn copies into authoritative originals. Source documents and curated metadata remain the basis; extractions, previews and reports are derived. DICOM previews are not diagnostic and the original DICOM files remain available. The integrated USB flow is available only on Linux; physical media and other operating systems require separate qualification."#,
    },
    Chapter {
        title: "2. People and data isolation",
        body: r#"The profile contains one or more people. Each person has a stable identifier, a displayed name and separate paths for source documents, metadata and local builds. Enabled people are validated before processing begins: a preflight error prevents the next stage from starting.

After preflight you can consult the summary and review duplicate documents. Selected exclusions apply only to the current session and do not modify the original files.

The model keeps archives separate by person. A person's documents, extraction cache, database, reports and generated pages must remain within that person's boundary. When organizing data, do not use a shared source folder for content that does not belong to that person. For an orderly USB export, keep original documents in the source directory, curated TOML files in `metadata/`, and databases, caches and pages under `local_build/`; assembly then creates `patients/<id-persona>/` with `documents/`, `medical_archive.db` and `web/`. Keep a stable ID for each person, preserve original document names, and never mix people in one directory. `generated/` in the example is illustrative; the profile path is `local_build`.

Purely synthetic layout example:

    profiles/demo/accounts.toml
    patients/demo-person/
      documents/       # synthetic sources for the person
      metadata/        # curated information and person configuration
      generated/       # local build output

These names illustrate one possible project organization; they are not paths required by the program. Actual paths are those saved in the profile and may be absolute or resolved relative to the base defined by the configuration format."#,
    },
    Chapter {
        title: "3. Configuration and metadata",
        body: r#"The TOML profile describes global settings and people. For each person configure at least an ID, displayed name, document directory, metadata directory, local build directory, enabled state and, where applicable, the expected volume identity. The configuration can also include consultation settings, ingestion filters and references to metadata files.

Teaching example with invented values:

    [global]
    config_version = 1

    [[person]]
    id = "demo-person"
    display_name = "Demonstration person"
    source_documents = "../patients/demo-person/documents"
    metadata_directory = "../patients/demo-person/metadata"
    local_build = "../patients/demo-person/generated"
    usb_uuid = "SYNTHETIC-REPLACE-IF-REQUIRED"
    enabled = true

Do not copy this example as a ready-to-use profile: the `usb_uuid` value is explicitly fictitious and the paths depend on the file location. Validate the configuration in the application before using it.

Curated metadata takes precedence over values derived from extraction. A manual correction must not be automatically replaced by an extracted result. In the desktop application, changes can be saved as a private draft even when the text is incomplete; only a valid application updates the active file. State files and imported outputs are generated, and a later import can overwrite them.

To create a dictionary that is not yet configured, in the «Configuration» tab choose a name beginning with `dizionario-` and ending in `.toml`, then press «Create empty dictionary». The file is created in the person's metadata folder only if that name does not already exist. Copy the displayed path into the dictionary field of the Account file, apply and reload the profile, then select the dictionary for editing. To add observation points, enter a `.toml` name in «New observation points file», add it, then edit and apply the draft.

In «Observations», «Import/update observations» imports the data and checks for conflicts with curated points. You can explicitly select «Exclude point» for the relevant person and repeat preflight before the build. The choice applies only to the session: the selected point is excluded from generated observation series, while the measurement may remain in derived points, original documents and extraction reports. Curated and imported files remain unchanged. If the data or context changes, review the conflicts again and repeat the choice.

For a point imported from a spreadsheet, the identifier consists of the normalized series name, date, source index, extraction index and row index. Source and extraction indices start at 1; the row index is the internal index plus 2. For example, `peso-2020-03-01-2-1-4` means series `peso`, interpreted date `2020-03-01`, second source, first extraction and row index 4. The date in the identifier is the date interpreted during import: if it is unexpected, check the source cell value and format and the configuration before assigning it clinical meaning.

In `observation_imports.toml`, the optional `local_time` and `time_of_day` columns can be mapped to source columns. Local time uses `HH:MM` or `HH:MM:SS`; the period accepts `morning`, `midday`, `evening` or the Italian terms `mattina`, `mezzogiorno`, `sera`. An explicit time in the date cell is preserved. If the same row specifies two different times, the import reports an error. Charts show periods at conventional positions, not as measured times; no time is inferred from free-form notes.

The XLS and XLSX temporal-cell conversion fix applies to new imports: to replace output generated before the fix, import the observations again. Importing clears previous exclusion choices. A new import can overwrite generated output and does not by itself guarantee that every conflict is resolved."#,
    },
    Chapter {
        title: "4. Installation guide",
        body: r#"## Prerequisites

Required tools depend on the formats to process. Office conversion requires Pandoc or LibreOffice according to the format; OCR for scanned PDFs requires PDFium and Tesseract with the expected language model. The application can start without some converters, but it then keeps the document cataloged and reports that its derived representation is unavailable.

## Sources and preparation

Scanning visits the source directory read-only, applies the configured inclusion and exclusion filters, and records recognized documents. Duplicates are retained for diagnosis and then deduplicated in the view used for processing. Supported archives may be staged; extracted files are derived and do not replace the original container.

After preflight, in the «AIFA» tab press «Review AIFA references» to load the medicines for the selected people. Search by name and active ingredient or with free text, select an exact candidate or one to review, and confirm it: SaniKey-ng verifies FI and RCP before saving the reference. If verification fails, the reference is not saved and the error appears next to the medicine and in the general message. You can also explicitly indicate a non-AIFA status.

Supported formats depend on the document type and available tools. The current catalog handles text, PDF, Markdown, HTML, JPEG/PNG images, some Office formats and DICOM. Office conversion requires Pandoc or LibreOffice according to the format; OCR of scanned PDFs requires PDFium and Tesseract with the expected language model. A converter that is missing or fails can produce a warning and leave the original document cataloged without a derived representation.

Source images do not receive direct OCR. For DICOM, originals remain available; previews are a consultation aid and are not diagnostic images. Before operational use, check build warnings and that the expected documents are present."#,
    },
    Chapter {
        title: "5. Build output",
        body: r#"For each person the build writes under `local_build`. The names of the main directories and files reflect the current code:

    generated/                     # example: local_build
      cache/extracted_text.json    # derived extraction cache
      database/medical_archive.db  # SQLite consultation database
      web/
        index.html                 # static entry point
        app.js
        style.css
        assets/
      rendered-documents/          # representations created for some formats
      web/data/                    # JSON exported for the frontend
      manifests/manifest.json      # build summary
      reports/build_report.json    # counts, duplicates and warnings
      checksums.sha256             # digest of local artifacts

The concrete structure may include additional files produced by active pipelines, such as parameter output, DICOM material, rendered documents and leaflets. The cache is derived and scoped to the person. Full, validation and forced-OCR modes do not reuse the cache.

`manifest.json` reports schema version, person ID, mode, document count, warnings and generation date. `build_report.json` reports counts, duplicates and warning messages. `checksums.sha256` contains digests of local artifacts. These files are informational for inspection and verification; they are not by themselves a USB-copy receipt.

Synthetic example of `manifests/manifest.json` (fields and types follow the generated format):

    {
      "schema_version": 1,
      "patient_id": "demo-person",
      "build_mode": "incremental",
      "documents": 2,
      "warnings": 1,
      "generated_at": "2026-01-15T10:30:00Z"
    }

Synthetic example of `reports/build_report.json`; the warning text below is invented:

    {
      "patient_id": "demo-person",
      "documents": 2,
      "derived_documents": 0,
      "dicom_instances": 0,
      "total_records": 2,
      "duplicates": 0,
      "warnings": 1,
      "warning_messages": ["Synthetic warning: conversion unavailable"]
    }

The IDs and values are illustrative; they identify no people and do not attest to a real build. The report schema may gain new fields as the product evolves.

The build progress bar combines selected people and completed phases using indicative weights: the percentage is not an estimate of remaining time. During OCR of a single document it may remain unchanged until the document finishes. 100% indicates that processing of the selected people is complete; still check the result and warnings.

The static frontend uses relative references and must be able to open offline from `file://`. This property of generated output does not by itself prove that every browser or medium has been qualified."#,
    },
    Chapter {
        title: "6. From build to USB drive",
        body: r#"Before distribution, check that the profile and metadata are valid, the build has finished, the report contains no unexpected warnings, and the local frontend opens without a network connection. Keep authoritative originals separate and protect local directories, which may contain health data.

The Linux USB panel assembles the build results of enabled people into a new image directory, rejects existing destinations or destinations overlapping inputs, and validates the manifest, checksums, links, database and frontend. The image root contains:

    index.html                    # index with links to people
    assets/sanikey-logo.svg
    SANIKEY-MANIFEST.json         # version, people and checksums
    patients/<person-id>/
      medical_archive.db
      documents/                  # copied sources
      web/                        # static frontend, data and resources
      medication-leaflets/        # if present in the build
      rendered-documents/         # if present
      technical/                  # if present
      dicom-media/                # if present
      dicom-previews/             # if present
      dicom-viewers/              # if present

Each person also receives `web/usb-info.js` with copy information, version and strategy. Validation checks the root index, manifest and checksums, as well as required artifacts and internal links.

Linux copying updates the `SaniKey` folder on the selected volume: files inside it may be replaced or removed, while other files on the volume remain intact. The volume must be mounted and the selected root must exist. Before copying, the code reads mount, filesystem, UUID and available space, then applies configured UUIDs, the exFAT requirement and the minimum-space margin. Synchronization rejects overlapping trees and symbolic links and verifies written files; other volume contents remain intact. The interface requires explicit confirmation and shows the verification result. Open `SaniKey/index.html` on the volume; previous root-level copies are not removed.

The image contains health documents and information. The manifest includes people IDs and displayed names, configured UUIDs and checksums; `usb-info.js` includes the person's UUID and generation details. Protect the medium and temporary image as private data, verify the destination before authorizing the copy, and do not share these files in logs or public reports.

The application and USB build in this GUI are Linux-specific. Physical USB volumes and Windows and macOS remain to be qualified; tests with temporary directories are not evidence on real media. Static consultation does not require a local service on the computer that opens the index."#,
    },
    Chapter {
        title: "7. Warnings, errors and resumption",
        body: r#"The build can finish with non-blocking warnings, for example when an external converter is unavailable or cannot produce a valid derivative. Read `reports/build_report.json` and the summary shown by the application; the warning count alone is not enough to determine whether the expected content is complete.

If a person fails during `build_all`, outputs for people already completed are retained for an incremental resumption. Do not manually delete output to “start from zero” without knowing which files are generated and which are authoritative. The cache can be invalidated or excluded according to the build mode; sources remain separate.

When you exit the desktop app, wait for any active operation to finish before choosing «Save session and close»; saving is unavailable while a worker is running. Save or discard Configuration drafts first; unsaved draft text is not included. The app saves verifiable selections, completed builds and the USB image for a later resume. On the next start, it checks the profile and input fingerprints and asks before restoring. Changed inputs invalidate affected build results and the USB image; observation conflicts are rediscovered, and a USB copy always needs fresh validation. Choose «Exit without saving» to leave without a snapshot. Session saving and resume are disabled on Windows because private directory ACLs are not verified.

For an error, record the selected person, phase, code and diagnostic message without copying clinical content into shared tickets or logs. Diagnostic logging and tracing can contain private data and require deliberate activation; they are disabled at startup. Use only synthetic fixtures in public reports."#,
    },
    Chapter {
        title: "8. Glossary and limits",
        body: r#"Build: local processing of one person that produces a database, export, frontend and reports.

Curated metadata: information supplied or corrected by the operator, authoritative relative to derived values.

Derived: a file produced by extraction, conversion, preview or generation. It can be recreated and does not replace the original.

Manifest: structured summary of a build. It is not a distribution certificate.

Offline frontend: static pages and local resources that do not require a SaniKey-ng service; the expected output can be opened from file://.

USB: the final product must be copied to and verified on the expected volume. The end-to-end assembly and physical-media flow is not yet qualified in this version.

This guide describes implemented functions and known qualification limits. It does not certify that every converter is available, nor that Windows, macOS or real USB media are qualified."#,
    },
    Chapter {
        title: "9. Guide, trace, preferences and information",
        body: r#"«Guide», «Trace», «Preferences» and «Information» are separate tabs in the side navigation. «Guide» opens this manual in an independent window with a navigable index. «Trace» contains the logging controls; «Information» shows the version and licenses. «Preferences» opens personal settings independent of profiles: language, font, interface and editor sizes, text colors and background colors. Press «Apply» to activate the preferences and language immediately without saving them. Press «Save GUI settings» to persist them. «Restore defaults» restores and applies the default values immediately without saving them; press Save if you want to keep them. The check reports low contrast.

The «Initial editor» preference offers guided, advanced TOML and external modes. When selecting the external editor you can specify the program to start. From the Configuration tab press «Open external editor»: SaniKey-ng prepares a private temporary file and passes it to the program. The editor may remain open. Save changes there, then press «Import changes from editor» to load them explicitly into the SaniKey-ng draft. This step does not apply the draft to the profile. Review and validate imported text before pressing «Apply». «Close editor session» removes the temporary file but does not terminate the external program.

In the «Trace» tab, choose «Events», «Diagnostics» or «Full trace», then «Enable / apply level». Diagnostics and Full trace can record health data, paths and other private text shown in the GUI: first tick the explicit confirmation for this session. Events does not record private GUI text. To stop logging press «Disable»; the setting cannot be changed while an activity is in progress.

Logging is disabled at startup, limited to the session and does not reconstruct earlier actions. Trace and diagnostics have progressive coverage and may omit information. Treat log files as private data and check their contents before sharing them."#,
    },
    Chapter {
        title: "10. Configuration files and errors",
        body: concat!(
            r#"## Files and formats

### `accounts.toml`
Stores global settings and people. It defines paths and references used by the other files.

### Search dictionary
The TOML file selected by `search.dictionary` stores canonical terms, synonyms and months. Its path may be global or person-specific; parameter rules refer to dictionary terms.

### Shared parameter rules
The shared file is named `parameters.toml` next to the dictionary; without a dictionary the expected path is `metadata/parameters.common.toml`. Shared rules provide the base for people that use them.

### Person parameter rules — `parameters.toml`
The file in a person's metadata directory adds or overrides shared rules with the same IDs. Terms must exist in the configured dictionary.

### `problems.toml`
Stores the person's curated problems. IDs are referenced by related metadata.

### `medications.toml`
Stores curated medicines and the IDs used by therapies and leaflets.

### `medication_leaflets.toml`
Links medicines to local FI/RCP files and records explicitly unavailable AIFA entries; `medication_id` must refer to `medications.toml`.

### `therapies.toml`
Describes therapies and medicine references; check IDs and dates with `medications.toml`.

### `procedures.toml`
Stores curated procedures with unique IDs and optional dates.

### `observations.toml`
Stores curated observations for the person. Keep them distinct from imported observations.

### `observations/series.toml`
Defines series and units used by observation points. Point files under `observations/` must use existing series IDs.

### `observation_imports.toml`
Maps sources and columns to series and imported points. It depends on `accounts.toml`, the documents directory and series; import output is kept separately.

### `timeline_events.toml`
Stores curated events and document references; keep IDs stable.

### `document_tags.toml`
Maps tags to discovered document IDs; recheck references after changing sources or filters.

### `clinical_summary.toml`
Stores the curated clinical summary, separately from generated summaries and other output.

### Observation points and import state
Point files under `observations/` are discovered dynamically. `observations/import_state.toml`, `observations/imported/import_state.toml`, `observations/imported/series.toml` and `observations/imported/points.toml` are importer state or output; do not edit them to correct sources.

## Dependencies and recommended order

    accounts.toml
        ↓ defines paths and references
    curated files and person parameters
        ↓ use the configured IDs and directories
    observation_imports.toml
        ↓ reads sources and produces derived output
    preflight → import → build → validate USB export

`accounts.toml` is the main profile, with root `[global]` and `[[person]]` entries. The schema version is `global.config_version`; `global.repository_version` is accepted as a compatible alias. People retain the order in the file. Each person defines `id`, `display_name`, `source_documents`, `metadata_directory`, `local_build`, `enabled` and optionally `usb_uuid`. IDs are stable and unique. Relative paths are anchored to the profile directory, or to the repository root when the file is under `config/`; source, metadata and output paths must remain separate.

Global sections `[global.ui]`, `[global.search]`, `[global.ingestion]` and `[global.usb]` provide defaults. A person's `ui` and `search` sections override global values; that person's `ingestion.exclude_patterns` and `include_patterns` are added to the global lists. UI accepts `accent_color` `#rrggbb`, density `compact`/`comfortable`, `default_tab` `advanced`/`documents`/`timeline`/`summary`, `timeline_order` `asc`/`desc`, `document_link_mode` `usb-relative`, `subtitle`, `background_image` and `background_opacity` from 0 to 1. Defaults are color `#2563eb`, density `comfortable`, `documents` tab, `desc` timeline, `usb-relative` links, subtitle «Personal health archive» and opacity `0.1`. Search uses an optional `dictionary` and positive `advanced_index_warning_mb` (default 25). USB uses `usb_uuid`, `require_exfat` (default false), positive `min_free_space_mb` (default 256) and `copy_strategy` (`portable` or `rsync-preferred`, default `rsync-preferred`). Unknown keys are rejected.

The dictionary specified by `search.dictionary` is TOML with `terms` and `months` maps; each canonical key has a list of expansions. It is optional. Filters are path patterns, not regular expressions.

Curated metadata files are TOML in the person's directory. Loaded schemas include `clinical_summary.toml`, `document_tags.toml`, `medication_leaflets.toml`, `medications.toml`, `observations.toml`, `procedures.toml`, `problems.toml`, `therapies.toml` and `timeline_events.toml`; `medication_leaflets.toml` can contain both `leaflet` and `unavailable` entries. The observation import layout maps sources and columns to imported fields, including `local_time` (`HH:MM` or `HH:MM:SS`) and `time_of_day` (`morning`, `midday`, `evening` or the Italian equivalents). Observation outputs can include `observations/series.toml`, points under `observations/` and `observations/imported/series.toml`, `points.toml` and `import_state.toml`: these are generated artifacts, not curated data to edit in order to correct a source. `parameters.toml` contains shared rules and the person's parameter file can add local rules; dictionaries and aliases have a separate schema. Do not invent keys: use the guided editor or an empty template created by the program. Imported data and output files are derived; curated files are authoritative inputs. JSON is used in exported artifacts, not as a replacement for source TOML files.

Curated metadata fields: `clinical_summary.toml` accepts optional string `summary`. `document_tags.toml` uses `[tags]` with a document ID key and a list of string tags. Each `[[problem]]` requires `id` and `title` and may have `status` (default `unknown`). Each `[[medication]]` requires `id` and `name`; `active_ingredient`, `form` and `strength_per_unit` are optional. Each `[[leaflet]]` requires `medication_id`, `codice_sis` and `aic6`; `downloaded_at` and `source_fingerprint` are optional and indicate download date and source fingerprint. Each `[[unavailable]]` requires `medication_id`; `reason` accepts only `non_aifa` (default). Each `[[therapy]]` requires `medication_id`; `id` is optional and generated when absent; `start_date`, `end_date`, `dosage`, `role`, a `schedule` list and `instructions` are optional. Each `[[procedure]]` requires `id` and `title`, with optional `date` and default `unknown` status. Each `[[observation]]` requires `id`, `kind` and `value`, with optional `date`. Each `[[event]]` requires `id` and `title`; `start_date`, `end_date` and a `links` list are optional and `source` defaults to `manual`. Tags and other arrays are lists of strings; dates are text according to the application schema and must use the documented date format, not be inferred from free-form notes.

For `observations/series.toml`, each `[[series]]` requires `id`, `name` and `value_type`; `unit`, `description` and `synonyms` are optional and `warn_duplicate_same_day` defaults to true. Each point requires `id`, `series_id`, `observation_date`, `source_type` and `source_reference`; it can include `local_time`, `time_of_day`, `numeric_value`, `text_value`, `systolic`, `diastolic`, `pulse` and `note`. Time and period must use the forms above. Do not mix import output with curated data: the importer keeps results under `observations/imported/` and state under the `imported` directory.

`observation_imports.toml` requires a `series` array; each `[[series]]` requires `id`, `name` and `value_type`, with optional `unit`, `description` and `warn_duplicate_same_day` (default true). It also requires `source`; each `[[source]]` requires `path` and at least one extraction with `series_id` and `[source.columns]` (roles → column names). `source_reference` is optional and defaults to the path; `extract` can contain multiple extractions. Optional source options are `sheet`, `header_row` or `header_rows`, `data_start_row`, `fill_down`, `layout` and `matrix`. Extraction options are `note_columns`, `note_join` (default `; `), `static_note`, `date_policy` (default `exact`) and `skip_invalid_dates`; `compound_value` can specify `column` and a regular-expression `pattern`. The columns map supports roles such as `date`, `numeric_value`, `text_value`, `systolic`, `diastolic`, `pulse`, `local_time` and `time_of_day`; extra keys or values of the wrong type are rejected. Relative paths are resolved against `source_documents` and must point to supported CSV or spreadsheet files. For `parameters.toml`, allowed `number_formats` values are `integer`, `decimal-comma`, `decimal-point`, `grouped-comma-decimal-point` and `grouped-point-decimal-comma`; `conversions` is a list of tables with `from_unit`, `to_unit`, `multiplier` and `offset`. The validator rejects unknown keys, missing required fields, unsupported enums and inverted ranges.

For `layout = "repeating_matrix"`, `matrix.year`, `matrix.start_month` and `matrix.date_column_start` are required numbers; the last is the first date column, numbered from 1. `matrix.value_rows` is a non-empty list of value-row labels. `matrix.block_height` is the block height and defaults to the number of labels plus one. `matrix.date_column`, `matrix.label_column` and `matrix.value_column` name the virtual columns used by extractions and default to `Data`, `label` and `value`. The month advances when the day decreases in the header. With `date_policy = "year_start"` or `"period_start"`, assigned dates are conventional approximations, not evidence of the measurement day; `exact` requires a recognizable date.

The parameter-rules TOML (called `parameters.toml` in the corpus; the actual name is chosen by the profile) can be shared and per person. The shared file is required when the combination is used; the person file is optional and replaces rules with the same IDs. The person's `[discovery]` replaces the shared section only when present. `discovery` accepts positive thresholds `min_label_length`, `max_label_length`, `max_label_words`, `min_occurrences`, `min_distinct_documents`, `min_distinct_dates` and `excluded_labels`. `[parameters.<id>]` requires `display_name`, `term`, `version`, `value_type` (`scalar`/`qualified-scalar`), `number_formats`, `unit_policy` (`required`, `allowed-but-unknown`, `assume-configured-unit`) and `enabled`. `term` must exist in the search dictionary. Optional fields are `series_id`, `units`, `canonical_unit`, `assumed_unit`, `minimum`, `maximum`, `document_categories`, `required_context`, `excluded_context`, `conversions`, `specimen` and `default_specimen_labels`; limits must be coherent and `assumed_unit` is required by the corresponding unit policy. Allowed numeric formats are `integer`, `decimal-comma`, `decimal-point`, `grouped-comma-decimal-point` and `grouped-point-decimal-comma`; each conversion has `from_unit`, `to_unit`, `multiplier` and `offset`. Aliases and dictionaries extend recognized names without changing source identity. The effective metadata directories and references come from the profile; corpus examples are illustrative and are not default paths.

Desktop preferences are private to the user, separate from the profile and not required by the generator. Editor drafts are text TOML: save an incomplete draft if needed, but apply only after validation. Check headers, IDs and references before applying; if the active file changes externally, reload and compare instead of overwriting it.

## Messages and errors

The panel classifies outcomes as configuration, privacy or USB. «Cancelled» indicates a cooperative request; the destination may be partially updated, so check the volume before repeating the same operation. Build warnings are not blocking errors: consult the person's report and check which derivatives are missing.

For a profile or metadata TOML, invalid syntax, key, value or field prevents parsing: correct the indicated line and validate again. A duplicate ID or missing reference requires unique IDs and updated references. A missing, unreadable or overlapping path, or an existing destination, requires correcting the path and permissions without moving the sources. For an import, check column names, date/time formats and conflicts with curated points; do not assign clinical meaning to an unexpectedly interpreted date.

For a build, read, conversion or database errors indicate an inaccessible file, a missing/failed converter or an invalid artifact; consult the technical report, check the original and repeat the build after correcting the cause. For USB, an invalid source or manifest requires a new validation/assembly; insufficient space requires free space beyond the configured margin; a changed UUID, filesystem, mount or identity requires stopping and selecting the volume again; a copy or verification error requires checking the summary and repeating on the same volume. Copying into the `SaniKey` folder preserves other files on the volume.

The Italian supplement `guide_error_reference_it.md` collects the stable-ID errors inventoried and their verified remedies, along with reviewed ID-less messages and classes of dynamic detail. Tests compare known literal IDs in source and guide; they do not prove formal completeness or validate every remedy. Paths, OS causes and details from services, UDisks/polkit, converters and libraries remain variable and are not exhaustively enumerated. Read the complete message in the operation context; note the phase, code and attempted remedy. Do not share personal paths, diagnostic logs or health data. If an external message is unclear, first check permissions, space and source files, then retain the full detail locally for support."#,
            "\n\n",
            include_str!("guide_error_reference_it.md")
        ),
    },
];
