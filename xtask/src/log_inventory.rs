//! Source-level inventory for planning and auditing logging instrumentation.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use quote::ToTokens;
use serde_json::json;
use syn::visit::{self, Visit};
use syn::{
    Attribute, ExprCall, ExprClosure, ExprPath, ForeignItemFn, ImplItemFn, ItemFn, ItemForeignMod,
    ItemImpl, ItemMacro, ItemMod, ItemTrait, Macro, Meta, TraitItemFn,
};

/// Print a deterministic inventory of the product crates, excluding test files.
pub(crate) fn run() -> Result<(), String> {
    run_with_mode(false)
}

/// Print structural entries that are missing from the persistent ID registry.
pub(crate) fn run_raw() -> Result<(), String> {
    run_with_mode(true)
}

fn run_with_mode(unregistered_only: bool) -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let registry_path = root.join("docs/process/log-inventory.json");
    let registry_source = match fs::read_to_string(&registry_path) {
        Ok(source) => Some(source),
        Err(error) if unregistered_only && error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(format!("{}: {error}", registry_path.display())),
    };
    let registry = registry_source
        .as_deref()
        .map(parse_id_registry)
        .transpose()
        .map_err(|error| format!("{}: {error}", registry_path.display()))?;
    let mut files = Vec::new();
    for package in [
        "sanikey-core",
        "sanikey-cli",
        "sanikey-desktop",
        "sanikey-windows-volume",
        "sanikey-macos-volume",
    ] {
        collect_sources(&root.join("crates").join(package).join("src"), &mut files)?;
    }
    files.sort();
    let mut functions = Vec::new();
    let mut opaque_macros = Vec::new();
    let mut trace_hints = Vec::new();
    let mut trace_macro_hints = Vec::new();
    let mut trace_function_hints = Vec::new();
    let mut compact_links = Vec::new();
    for path in files {
        let source =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let syntax =
            syn::parse_file(&source).map_err(|error| format!("{}: {error}", path.display()))?;
        let relative = path
            .strip_prefix(&root)
            .map_err(|error| error.to_string())?;
        let mut visitor = Inventory::default();
        visitor.visit_file(&syntax);
        let file = relative.to_string_lossy().replace('\\', "/");
        let structural_entries = structural_keys(&file, &visitor.entries);
        let ids: Vec<Option<String>> =
            registry_ids_for_keys(&structural_entries, registry.as_ref());
        if unregistered_only {
            for (ordinal, ((key, id), item)) in structural_entries
                .iter()
                .zip(&ids)
                .zip(&visitor.entries)
                .enumerate()
            {
                functions.push(json!({
                    "id": id,
                    "ordinal": ordinal,
                    "file": key.file,
                    "scope": key.scope,
                    "kind": key.kind,
                    "name": key.name,
                    "conditions": key.conditions,
                    "occurrence": key.occurrence,
                    "instrument_attribute": item.instrument_attribute,
                    "abi": item.abi,
                    "coverage": {"status": "unreviewed"},
                }));
            }
            continue;
        }
        let ids: Vec<String> = ids.into_iter().enumerate().map(|(index, id)| {
            id.ok_or_else(|| format!(
                "chiave non registrata: {:?}; aggiornare docs/process/log-inventory.json con lo script (vedere cargo xtask log-inventory-raw)",
                structural_entries[index]
            ))
        }).collect::<Result<_, _>>()?;
        for (ordinal, item) in visitor.entries.into_iter().enumerate() {
            compact_links.push(CompactLink {
                id: ids[ordinal].clone(),
                file: file.clone(),
                ordinal,
                owner_id: item.owner.map(|owner| ids[owner].clone()),
            });
            functions.push(json!({
                "id": ids[ordinal],
                "file": file,
                "ordinal": ordinal,
                "occurrence": structural_entries[ordinal].occurrence,
                "kind": item.kind,
                "scope": item.scope,
                "name": item.name,
                "conditions": item.conditions,
                "instrument_attribute": item.instrument_attribute,
                "outer_trace_macro": item.outer_trace_macro,
                "outer_trace_wrapper": item.outer_trace_wrapper,
                "abi": item.abi,
                "coverage": {"status": "unreviewed"},
            }));
        }
        trace_macro_hints.extend(visitor.opaque_macros.iter()
            .filter(|(_, path, kind)| *kind == "invocation" && is_trace_macro_hint(path))
            .map(|(scope, path, _)| json!({"file": file, "scope": scope, "path": path, "hint": "trace macro name; not proof of symbol coverage"})));
        opaque_macros.extend(visitor.opaque_macros.into_iter().map(
            |(scope, path, kind)| json!({"file": file, "scope": scope, "path": path, "kind": kind}),
        ));
        trace_hints.extend(visitor.trace_current_sites.into_iter().map(|scope| json!({"file": file, "scope": scope, "hint": "trace_current call site; not proof of symbol coverage"})));
        trace_function_hints.extend(visitor.trace_function_sites.into_iter().map(|(scope, path)| json!({"file": file, "scope": scope, "path": path, "hint": "trace wrapper name; not proof of symbol coverage"})));
    }
    if unregistered_only {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({"schema":1,"entries":functions}))
                .map_err(|error| error.to_string())?
        );
        return Ok(());
    }
    let reviews = parse_review_manifest(
        registry_source
            .as_deref()
            .expect("required inventory was read"),
        &root,
    )
    .map_err(|error| format!("{}: {error}", registry_path.display()))?;
    annotate_reviews(&mut functions, &reviews);
    annotate_instrumentation(&mut functions, registry_source.as_deref().unwrap())?;
    let compact_view = build_compact_view(&functions, &compact_links);
    let report = json!({
        "schema": 1,
        "inventory": "docs/process/log-inventory.json",
        "entries": functions,
        "compact_view": compact_view,
        "opaque_macros": opaque_macros,
        "trace_current_call_sites": trace_hints,
        "trace_macro_call_sites": trace_macro_hints,
        "trace_function_call_sites": trace_function_hints,
        "limitations": [
            "instrumented e trace_tests riportano solo osservazioni esplicite: null significa non verificato, non assenza di codice o di test.",
            "Inventario sintattico: gli attributi di strumentazione non dimostrano la copertura a runtime.",
            "Gli esiti covered ed exception sono revisioni manuali con evidenza; non sono dedotti dagli indizi sintattici.",
            "L'evidenza registrata è testo fornito dal revisore e la sua validità semantica non è verificata automaticamente.",
            "I token e gli attributi macro non sono espansi; funzioni generate richiedono un inventario separato.",
            "Le condizioni cfg sono riportate come sintassi ereditata, ma non valutate per piattaforma o feature.",
            "Gli elementi con cfg_attr sono conservati salvo esclusione indipendente: l'attributo condizionale potrebbe non applicarsi in produzione.",
            "Le dichiarazioni FFI sono elencate ai confini sintattici; argomenti e risultati effettivamente scambiati non sono osservati.",
            "Le chiamate a simboli esterni non sono collegate automaticamente alle dichiarazioni FFI; macro e risoluzione dei nomi possono nascondere il confine effettivo.",
            "Gli ID opachi provengono dal registro persistente e non cambiano per modifiche adiacenti.",
            "L'occorrenza distingue chiavi strutturali duplicate nell'ordine di visita; la modifica di duplicati può cambiare l'associazione. Closure e macro duplicate restano ambigue e non vanno promosse automaticamente.",
            "Le chiamate trace_current sono indizi sintattici separati e non dimostrano la strumentazione di un simbolo.",
            "Le macro trace_*_call sono riconosciute solo dal nome; i loro token non sono espansi e la presenza non prova la copertura.",
            "Le funzioni wrapper di tracing sono riconosciute solo dal nome e possono includere falsi positivi; la presenza non prova la copertura.",
            "Sono escluse le directory tests, i file tests.rs e *_tests.rs e gli elementi marcati cfg(test) o test.",
            "I file esterni di moduli non ereditano automaticamente le condizioni cfg della dichiarazione nel file padre; la verifica dei moduli condizionali resta necessaria."
        ]
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?
    );
    Ok(())
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct EntryKey {
    file: String,
    scope: String,
    kind: String,
    name: String,
    conditions: Vec<String>,
    occurrence: usize,
}

#[derive(Debug)]
struct IdRegistry {
    ids: HashMap<EntryKey, String>,
}

fn parse_id_registry(source: &str) -> Result<IdRegistry, String> {
    let registry: serde_json::Value =
        serde_json::from_str(source).map_err(|error| format!("JSON non valido: {error}"))?;
    if registry["schema"].as_u64() != Some(1) {
        return Err("schema del registro ID non supportato (atteso 1)".into());
    }
    let next_id = registry["next_id"]
        .as_u64()
        .ok_or_else(|| "next_id deve essere un intero non negativo".to_string())?;
    let records = registry["entries"]
        .as_array()
        .ok_or_else(|| "entries deve essere un array".to_string())?;
    let mut ids = HashSet::new();
    let mut numeric_ids = Vec::new();
    let mut keys = HashMap::new();
    for (index, record) in records.iter().enumerate() {
        let prefix = format!("entries[{index}]");
        let id = record["id"]
            .as_str()
            .filter(|id| {
                id.len() > 1
                    && id.starts_with('T')
                    && id[1..].bytes().all(|byte| byte.is_ascii_digit())
            })
            .ok_or_else(|| format!("{prefix}.id deve avere formato T seguito da cifre"))?;
        let numeric = id[1..]
            .parse::<u64>()
            .map_err(|_| format!("{prefix}.id fuori intervallo: {id}"))?;
        if !ids.insert(id.to_string()) {
            return Err(format!("ID duplicato nel registro: {id}"));
        }
        numeric_ids.push(numeric);
        let string_field = |field: &str| {
            record[field]
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("{prefix}.{field} deve essere una stringa"))
        };
        let conditions = record["conditions"]
            .as_array()
            .ok_or_else(|| format!("{prefix}.conditions deve essere un array"))?
            .iter()
            .map(|condition| {
                condition
                    .as_str()
                    .map(str::to_string)
                    .ok_or_else(|| format!("{prefix}.conditions deve contenere stringhe"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let occurrence = record["occurrence"]
            .as_u64()
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| format!("{prefix}.occurrence deve essere un intero non negativo"))?;
        let key = EntryKey {
            file: string_field("file")?,
            scope: string_field("scope")?,
            kind: string_field("kind")?,
            name: string_field("name")?,
            conditions,
            occurrence,
        };
        if keys.insert(key.clone(), id.to_string()).is_some() {
            return Err(format!(
                "chiave strutturale duplicata nel registro: {key:?}"
            ));
        }
    }
    if numeric_ids.iter().any(|id| *id >= next_id) {
        return Err("next_id deve essere maggiore di tutti gli ID assegnati".into());
    }
    Ok(IdRegistry { ids: keys })
}

fn structural_keys(file: &str, entries: &[Entry]) -> Vec<EntryKey> {
    let mut occurrences = HashMap::<(String, String, String, String, Vec<String>), usize>::new();
    entries
        .iter()
        .map(|entry| {
            let base = (
                file.to_string(),
                entry.scope.clone(),
                entry.kind.to_string(),
                entry.name.clone(),
                entry.conditions.clone(),
            );
            let occurrence = occurrences.entry(base.clone()).or_default();
            let key = EntryKey {
                file: base.0,
                scope: base.1,
                kind: base.2,
                name: base.3,
                conditions: base.4,
                occurrence: *occurrence,
            };
            *occurrence += 1;
            key
        })
        .collect()
}

fn registry_ids_for_keys(keys: &[EntryKey], registry: Option<&IdRegistry>) -> Vec<Option<String>> {
    keys.iter()
        .map(|key| registry.and_then(|registry| registry.ids.get(key)).cloned())
        .collect()
}

#[derive(Debug)]
struct ReviewRecord {
    status: String,
    evidence: String,
    evidence_file: String,
    rationale: Option<String>,
}

fn annotate_reviews(entries: &mut [serde_json::Value], reviews: &HashMap<String, ReviewRecord>) {
    for entry in entries {
        let id = entry["id"].as_str().expect("inventory entries have ids");
        entry["coverage"] = match reviews.get(id) {
            Some(review) => {
                let mut outcome = json!({
                    "status": review.status,
                    "evidence": review.evidence,
                    "evidence_file": review.evidence_file,
                });
                if let Some(rationale) = &review.rationale {
                    outcome["rationale"] = json!(rationale);
                }
                outcome
            }
            None => {
                let mut outcome = json!({"status": "unreviewed"});
                if let Some(hint) = mechanical_exception_hint(
                    entry["kind"]
                        .as_str()
                        .expect("inventory entries have kinds"),
                ) {
                    outcome["suggested_exception_reason"] = json!(hint);
                }
                outcome
            }
        };
    }
}

/// Copy explicitly reviewed instrumentation and test references into the report.
fn annotate_instrumentation(entries: &mut [serde_json::Value], source: &str) -> Result<(), String> {
    let inventory: serde_json::Value =
        serde_json::from_str(source).map_err(|error| error.to_string())?;
    let records = inventory["entries"].as_array().ok_or("entries mancanti")?;
    let mut by_id = HashMap::new();
    for record in records {
        let id = record["id"].as_str().ok_or("ID mancante")?;
        if let Some(value) = record.get("instrumented")
            && !value.is_boolean()
        {
            return Err(format!("{id}: instrumented deve essere booleano"));
        }
        if let Some(value) = record.get("trace_tests")
            && !value.as_array().is_some_and(|tests| {
                tests
                    .iter()
                    .all(|test| test.as_str().is_some_and(|s| !s.trim().is_empty()))
            })
        {
            return Err(format!("{id}: trace_tests deve contenere nomi non vuoti"));
        }
        if let Some(reason) = record.get("instrumentation_exception")
            && (record.get("instrumented") != Some(&serde_json::Value::Bool(false))
                || !reason.as_str().is_some_and(|text| !text.trim().is_empty()))
        {
            return Err(format!(
                "{id}: eccezione richiede instrumented=false e motivazione"
            ));
        }
        by_id.insert(id, record);
    }
    for entry in entries {
        let id = entry["id"].as_str().ok_or("ID report mancante")?;
        if let Some(record) = by_id.get(id) {
            entry["instrumented"] = record
                .get("instrumented")
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            entry["trace_tests"] = record
                .get("trace_tests")
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            entry["instrumentation_exception"] = record
                .get("instrumentation_exception")
                .cloned()
                .unwrap_or(serde_json::Value::Null);
        }
    }
    Ok(())
}

/// Parse embedded reviews, allowing entries retired from the current source tree.
fn parse_review_manifest(
    source: &str,
    repository_root: &Path,
) -> Result<HashMap<String, ReviewRecord>, String> {
    let manifest: serde_json::Value =
        serde_json::from_str(source).map_err(|error| format!("JSON non valido: {error}"))?;
    if manifest["schema"].as_u64() != Some(1) {
        return Err("schema dell'inventario non supportato (atteso 1)".into());
    }
    let entries = manifest["entries"]
        .as_array()
        .ok_or_else(|| "il campo entries deve essere un array".to_string())?;
    let registered: HashMap<&str, &serde_json::Value> = entries
        .iter()
        .filter_map(|entry| Some((entry["id"].as_str()?, entry)))
        .collect();
    let mut seen = HashSet::new();
    let mut reviews = HashMap::new();
    for (index, entry_record) in entries.iter().enumerate() {
        let Some(record) = entry_record.get("review") else {
            continue;
        };
        let prefix = format!("entries[{index}].review");
        let id = entry_record["id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .ok_or_else(|| format!("entries[{index}].id deve essere una stringa non vuota"))?;
        if !seen.insert(id) {
            return Err(format!("ID duplicato nel registro revisioni: {id}"));
        }
        if !registered.contains_key(id) {
            return Err(format!("ID review senza record nell'inventario: {id}"));
        }
        let status = record["status"]
            .as_str()
            .ok_or_else(|| format!("{prefix}.status deve essere covered oppure exception"))?;
        if !matches!(status, "covered" | "exception") {
            return Err(format!(
                "{prefix}.status deve essere covered oppure exception"
            ));
        }
        let evidence = record["evidence"]
            .as_str()
            .map(str::trim)
            .filter(|evidence| !evidence.is_empty())
            .ok_or_else(|| format!("{prefix}.evidence deve descrivere una prova non vuota"))?;
        let evidence_file = record["evidence_file"]
            .as_str()
            .filter(|path| !path.is_empty())
            .ok_or_else(|| format!("{prefix}.evidence_file deve indicare un path relativo"))?;
        verify_evidence_file(repository_root, evidence_file)
            .map_err(|error| format!("{prefix}: {error}"))?;
        let rationale = match status {
            "exception" => Some(
                record["rationale"]
                    .as_str()
                    .map(str::trim)
                    .filter(|rationale| !rationale.is_empty())
                    .ok_or_else(|| format!("{prefix}.rationale è obbligatoria per un'eccezione"))?
                    .to_string(),
            ),
            _ => None,
        };
        let kind = registered[id]["kind"].as_str().unwrap_or_default();
        if status == "covered" && mechanical_exception_hint(kind).is_some() {
            return Err(format!(
                "{prefix}: {kind} richiede esito exception perché non ha una span runtime autonoma"
            ));
        }
        reviews.insert(
            id.to_string(),
            ReviewRecord {
                status: status.to_string(),
                evidence: evidence.to_string(),
                evidence_file: evidence_file.to_string(),
                rationale,
            },
        );
    }
    Ok(reviews)
}

fn verify_evidence_file(repository_root: &Path, relative_path: &str) -> Result<(), String> {
    if relative_path.starts_with('/')
        || relative_path.contains('\\')
        || relative_path.contains(':')
        || relative_path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(format!(
            "evidence_file deve essere relativo, normalizzato e senza componenti parent: {relative_path}"
        ));
    }
    let root = fs::canonicalize(repository_root)
        .map_err(|error| format!("impossibile risolvere la root del repository: {error}"))?;
    let candidate = root.join(relative_path);
    let evidence = fs::canonicalize(&candidate).map_err(|error| {
        format!("file di evidenza mancante o non leggibile ({relative_path}): {error}")
    })?;
    if !evidence.starts_with(&root) {
        return Err(format!(
            "il file di evidenza esce dal repository: {relative_path}"
        ));
    }
    if !evidence.is_file() {
        return Err(format!(
            "il file di evidenza non è un file regolare: {relative_path}"
        ));
    }
    Ok(())
}

/// Suggest a mechanical exception reason without deciding its review outcome.
fn mechanical_exception_hint(kind: &str) -> Option<&'static str> {
    match kind {
        "const_fn" | "const_method" => {
            Some("una funzione const non può chiamare API di tracing runtime nel proprio corpo")
        }
        "trait_declaration" => {
            Some("la dichiarazione del trait non ha un corpo; tracciare l'implementazione concreta")
        }
        _ => None,
    }
}

fn is_trace_macro_hint(path: &str) -> bool {
    let name = path.rsplit("::").next().unwrap_or(path);
    name.starts_with("trace_") && name.ends_with("_call")
}

/// Recognizes known wrapper names as hints, without proving instrumentation.
fn is_trace_function_hint(path: &str) -> bool {
    is_trace_macro_hint(path) || path.rsplit("::").next() == Some("trace_export_operation")
}

/// Recognize a whole-function invocation of a known trace macro with a matching label.
fn outer_trace_macro(block: &syn::Block, function: &str) -> Option<String> {
    let [statement] = block.stmts.as_slice() else {
        return None;
    };
    let macro_call = match statement {
        syn::Stmt::Macro(statement) => &statement.mac,
        syn::Stmt::Expr(syn::Expr::Macro(expression), _) => &expression.mac,
        _ => return None,
    };
    let name = macro_call.path.segments.last()?.ident.to_string();
    const KNOWN: &[&str] = &[
        "trace_aifa_call",
        "trace_build_call",
        "trace_build_operation_call",
        "trace_config_call",
        "trace_container_call",
        "trace_database_call",
        "trace_desktop_call",
        "trace_dicom_call",
        "trace_exports_call",
        "trace_exports_json_result_call",
        "trace_exports_optional_text_call",
        "trace_exports_projected_call",
        "trace_exports_text_call",
        "trace_exports_value_call",
        "trace_exports_values_call",
        "trace_frontend_call",
        "trace_integrity_call",
        "trace_inventory_call",
        "trace_office_call",
        "trace_parameter_call",
        "trace_parameter_report_call",
        "trace_parameter_rules_call",
        "trace_pdf_call",
        "trace_pipeline_call",
        "trace_text_call",
        "trace_usb_call",
    ];
    if !KNOWN.contains(&name.as_str()) {
        return None;
    }
    let first = macro_call.tokens.clone().into_iter().next()?;
    let label = syn::parse_str::<syn::LitStr>(&first.to_string())
        .ok()?
        .value();
    if label.rsplit("::").next()? != function {
        return None;
    }
    Some(format!("{name}: {label}"))
}

/// Recognize a whole-function invocation of a known trace wrapper.
fn outer_trace_wrapper(block: &syn::Block, function: &str) -> Option<String> {
    let [syn::Stmt::Expr(syn::Expr::Call(call), _)] = block.stmts.as_slice() else {
        return None;
    };
    let syn::Expr::Path(path) = call.func.as_ref() else {
        return None;
    };
    let name = path.path.segments.last()?.ident.to_string();
    const KNOWN: &[&str] = &[
        "trace_cli_call",
        "trace_command_call",
        "trace_command_call_extra",
        "trace_export_call",
        "trace_export_operation",
        "trace_metadata_call",
        "trace_observation_call",
        "trace_parse_call",
        "trace_vital_call",
    ];
    if !KNOWN.contains(&name.as_str()) {
        return None;
    }
    let syn::Expr::Lit(syn::ExprLit {
        lit: syn::Lit::Str(label),
        ..
    }) = call.args.first()?
    else {
        return None;
    };
    let label = label.value();
    if label.rsplit("::").next()? != function {
        return None;
    }
    Some(format!("{name}: {label}"))
}

fn collect_sources(directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in
        fs::read_dir(directory).map_err(|error| format!("{}: {error}", directory.display()))?
    {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        let kind = entry.file_type().map_err(|error| error.to_string())?;
        if kind.is_dir() && entry.file_name() != "tests" {
            collect_sources(&path, files)?;
        } else if kind.is_file()
            && path.extension().is_some_and(|extension| extension == "rs")
            && entry.file_name() != "tests.rs"
            && !entry.file_name().to_string_lossy().ends_with("_tests.rs")
        {
            files.push(path);
        }
    }
    Ok(())
}

#[derive(Default)]
struct Inventory {
    scope: Vec<String>,
    conditions: Vec<String>,
    entries: Vec<Entry>,
    opaque_macros: Vec<(String, String, &'static str)>,
    trace_current_sites: Vec<String>,
    trace_function_sites: Vec<(String, String)>,
    foreign_abi: Option<String>,
    owner: Option<usize>,
}

struct Entry {
    kind: &'static str,
    scope: String,
    name: String,
    conditions: Vec<String>,
    instrument_attribute: bool,
    outer_trace_macro: Option<String>,
    outer_trace_wrapper: Option<String>,
    abi: Option<String>,
    owner: Option<usize>,
}

#[derive(Debug)]
struct CompactLink {
    id: String,
    file: String,
    ordinal: usize,
    owner_id: Option<String>,
}

/// Build a derived partition while preserving every source entry as a member.
fn build_compact_view(entries: &[serde_json::Value], links: &[CompactLink]) -> serde_json::Value {
    #[derive(Debug)]
    struct Group {
        file: String,
        owner_id: Option<String>,
        first_ordinal: usize,
        members: Vec<(usize, String)>,
        states: HashMap<String, usize>,
    }

    let entry_by_id: HashMap<&str, &serde_json::Value> = entries
        .iter()
        .filter_map(|entry| Some((entry["id"].as_str()?, entry)))
        .collect();
    let mut groups: HashMap<(String, Option<String>), Group> = HashMap::new();
    for link in links {
        let entry = entry_by_id
            .get(link.id.as_str())
            .expect("compact links refer to inventory entries");
        let key = (link.file.clone(), link.owner_id.clone());
        let group = groups.entry(key).or_insert_with(|| Group {
            file: link.file.clone(),
            owner_id: link.owner_id.clone(),
            first_ordinal: link.ordinal,
            members: Vec::new(),
            states: HashMap::new(),
        });
        group.first_ordinal = group.first_ordinal.min(link.ordinal);
        group.members.push((link.ordinal, link.id.clone()));
        let status = entry["coverage"]["status"]
            .as_str()
            .unwrap_or("unreviewed")
            .to_string();
        *group.states.entry(status).or_default() += 1;
    }

    let mut groups: Vec<Group> = groups.into_values().collect();
    groups.sort_by(|left, right| {
        (&left.file, left.first_ordinal, &left.owner_id).cmp(&(
            &right.file,
            right.first_ordinal,
            &right.owner_id,
        ))
    });
    let rendered: Vec<serde_json::Value> = groups
        .into_iter()
        .map(|mut group| {
            group.members.sort_by_key(|(ordinal, _)| *ordinal);
            let members: Vec<String> = group.members.into_iter().map(|(_, id)| id).collect();
            let states = json!({
                "unreviewed": group.states.get("unreviewed").copied().unwrap_or(0),
                "covered": group.states.get("covered").copied().unwrap_or(0),
                "exception": group.states.get("exception").copied().unwrap_or(0),
            });
            let owner = match group.owner_id {
                Some(id) => {
                    let symbol = entry_by_id
                        .get(id.as_str())
                        .expect("symbol owners refer to inventory entries");
                    json!({
                        "type": "symbol",
                        "id": id,
                        "file": symbol["file"],
                        "kind": symbol["kind"],
                        "scope": symbol["scope"],
                        "name": symbol["name"],
                    })
                }
                None => json!({
                    "type": "file",
                    "file": group.file,
                }),
            };
            json!({"owner": owner, "members": members, "states": states})
        })
        .collect();
    json!({
        "policy": "Ogni voce appartiene una volta al simbolo lessicale più interno; le voci senza simbolo proprietario restano nel bucket del file. I conteggi riassumono gli stati individuali e non promuovono la copertura.",
        "groups": rendered,
    })
}

fn has_test_condition(meta: &Meta) -> bool {
    match meta {
        Meta::Path(path) => path.is_ident("test"),
        Meta::List(list) => {
            use syn::parse::Parser;
            use syn::punctuated::Punctuated;
            let Ok(items) =
                Punctuated::<Meta, syn::Token![,]>::parse_terminated.parse2(list.tokens.clone())
            else {
                return false;
            };
            let flags: Vec<bool> = items.iter().map(has_test_condition).collect();
            match list
                .path
                .segments
                .last()
                .map(|segment| segment.ident.to_string())
                .as_deref()
            {
                Some("all") => flags.iter().any(|flag| *flag),
                Some("any") => !flags.is_empty() && flags.iter().all(|flag| *flag),
                Some("not") => false,
                _ => false,
            }
        }
        Meta::NameValue(_) => false,
    }
}

fn meta_label(meta: &Meta) -> String {
    match meta {
        Meta::Path(path) => path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>()
            .join("::"),
        Meta::List(list) => {
            format!(
                "{}({})",
                list.path
                    .segments
                    .iter()
                    .map(|segment| segment.ident.to_string())
                    .collect::<Vec<_>>()
                    .join("::"),
                list.tokens
            )
        }
        Meta::NameValue(value) => {
            format!(
                "{}=<value>",
                value
                    .path
                    .segments
                    .iter()
                    .map(|segment| segment.ident.to_string())
                    .collect::<Vec<_>>()
                    .join("::")
            )
        }
    }
}

fn test_only(attributes: &[Attribute]) -> bool {
    attributes.iter().any(|attribute| {
        if attribute.path().is_ident("test") {
            return true;
        }
        if attribute.path().is_ident("cfg") {
            return attribute
                .meta
                .require_list()
                .ok()
                .and_then(|list| syn::parse2::<Meta>(list.tokens.clone()).ok())
                .is_some_and(|meta| has_test_condition(&meta));
        }
        // A conditional attribute does not necessarily apply in production:
        // cfg_attr(test, cfg(test)) leaves the item present when test is false.
        // Keep it unless an independent cfg proves it test-only.
        false
    })
}

/// Records syntax entries and their enclosing conditions and scopes.
impl Inventory {
    fn add(&mut self, kind: &'static str, name: String, attributes: &[Attribute]) -> usize {
        let index = self.entries.len();
        self.entries.push(Entry {
            kind,
            scope: self.scope.join("::"),
            name,
            conditions: self
                .conditions
                .iter()
                .cloned()
                .chain(
                    attributes
                        .iter()
                        .filter(|attribute| {
                            attribute.path().is_ident("cfg")
                                || attribute.path().is_ident("cfg_attr")
                        })
                        .map(|attribute| meta_label(&attribute.meta)),
                )
                .collect(),
            instrument_attribute: attributes.iter().any(|attribute| {
                attribute
                    .path()
                    .segments
                    .last()
                    .is_some_and(|segment| segment.ident == "instrument")
            }),
            outer_trace_macro: None,
            outer_trace_wrapper: None,
            abi: None,
            owner: self.owner,
        });
        index
    }

    fn enter_owner(
        &mut self,
        owner: usize,
        name: String,
        attributes: &[Attribute],
        f: impl FnOnce(&mut Self),
    ) {
        let previous_owner = self.owner.replace(owner);
        self.enter(name, attributes, f);
        self.owner = previous_owner;
    }

    fn enter(&mut self, name: String, attributes: &[Attribute], f: impl FnOnce(&mut Self)) {
        self.scope.push(name);
        let prior = self.conditions.len();
        self.conditions.extend(
            attributes
                .iter()
                .filter(|attribute| {
                    attribute.path().is_ident("cfg") || attribute.path().is_ident("cfg_attr")
                })
                .map(|attribute| meta_label(&attribute.meta)),
        );
        f(self);
        self.conditions.truncate(prior);
        self.scope.pop();
    }
}

/// Visits Rust syntax to inventory functions, macros and FFI declarations.
impl<'ast> Visit<'ast> for Inventory {
    fn visit_item_mod(&mut self, node: &'ast ItemMod) {
        if !test_only(&node.attrs) {
            self.enter(node.ident.to_string(), &node.attrs, |this| {
                visit::visit_item_mod(this, node)
            });
        }
    }

    fn visit_item_impl(&mut self, node: &'ast ItemImpl) {
        if !test_only(&node.attrs) {
            let self_type = node.self_ty.to_token_stream().to_string();
            let trait_name = node
                .trait_
                .as_ref()
                .map(|(_, path, _)| format!("trait:{}", path.to_token_stream()));
            self.enter(
                trait_name.map_or_else(
                    || format!("impl:{self_type}"),
                    |trait_name| format!("impl:{self_type}::{trait_name}"),
                ),
                &node.attrs,
                |this| visit::visit_item_impl(this, node),
            );
        }
    }

    fn visit_item_trait(&mut self, node: &'ast ItemTrait) {
        if !test_only(&node.attrs) {
            self.enter(node.ident.to_string(), &node.attrs, |this| {
                visit::visit_item_trait(this, node)
            });
        }
    }

    fn visit_item_foreign_mod(&mut self, node: &'ast ItemForeignMod) {
        let abi = node
            .abi
            .name
            .as_ref()
            .map_or_else(|| "C".into(), |name| name.value());
        let previous = self.foreign_abi.replace(abi.clone());
        self.enter(format!("extern:{abi}"), &node.attrs, |this| {
            visit::visit_item_foreign_mod(this, node)
        });
        self.foreign_abi = previous;
    }

    fn visit_impl_item_fn(&mut self, node: &'ast ImplItemFn) {
        if !test_only(&node.attrs) {
            let owner = self.add(
                if node.sig.constness.is_some() {
                    "const_method"
                } else {
                    "method"
                },
                node.sig.ident.to_string(),
                &node.attrs,
            );
            self.entries[owner].owner = Some(owner);
            self.entries[owner].outer_trace_macro =
                outer_trace_macro(&node.block, &node.sig.ident.to_string());
            self.entries[owner].outer_trace_wrapper =
                outer_trace_wrapper(&node.block, &node.sig.ident.to_string());
            self.enter_owner(owner, node.sig.ident.to_string(), &node.attrs, |this| {
                visit::visit_impl_item_fn(this, node)
            });
        }
    }

    fn visit_trait_item_fn(&mut self, node: &'ast TraitItemFn) {
        if !test_only(&node.attrs) {
            let owner = self.add(
                if node.default.is_some() {
                    "trait_default"
                } else {
                    "trait_declaration"
                },
                node.sig.ident.to_string(),
                &node.attrs,
            );
            self.entries[owner].owner = Some(owner);
            self.entries[owner].outer_trace_macro = node
                .default
                .as_ref()
                .and_then(|block| outer_trace_macro(block, &node.sig.ident.to_string()));
            self.entries[owner].outer_trace_wrapper = node
                .default
                .as_ref()
                .and_then(|block| outer_trace_wrapper(block, &node.sig.ident.to_string()));
            self.enter_owner(owner, node.sig.ident.to_string(), &node.attrs, |this| {
                visit::visit_trait_item_fn(this, node)
            });
        }
    }

    fn visit_expr_closure(&mut self, node: &'ast ExprClosure) {
        self.add("closure", "<closure>".into(), &node.attrs);
        visit::visit_expr_closure(self, node);
    }

    fn visit_expr_call(&mut self, node: &'ast ExprCall) {
        if let syn::Expr::Path(ExprPath { path, .. }) = node.func.as_ref() {
            let name = path
                .segments
                .last()
                .map(|segment| segment.ident.to_string());
            if name.as_deref() == Some("trace_current") {
                self.trace_current_sites.push(self.scope.join("::"));
            } else if name.as_deref().is_some_and(is_trace_function_hint) {
                self.trace_function_sites
                    .push((self.scope.join("::"), name.unwrap()));
            }
        }
        visit::visit_expr_call(self, node);
    }

    fn visit_macro(&mut self, node: &'ast Macro) {
        let path = node
            .path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>()
            .join("::");
        self.opaque_macros
            .push((self.scope.join("::"), path.clone(), "invocation"));
        self.add("macro_invocation", path, &[]);
    }

    fn visit_item_macro(&mut self, node: &'ast ItemMacro) {
        if let Some(name) = &node.ident {
            let name = name.to_string();
            self.add("macro_definition", name.clone(), &node.attrs);
            self.opaque_macros
                .push((self.scope.join("::"), name, "definition"));
        } else {
            visit::visit_item_macro(self, node);
        }
    }

    fn visit_foreign_item_fn(&mut self, node: &'ast ForeignItemFn) {
        if !test_only(&node.attrs) {
            let owner = self.add("ffi_declaration", node.sig.ident.to_string(), &node.attrs);
            self.entries[owner].owner = Some(owner);
            if let Some(entry) = self.entries.last_mut() {
                entry.abi = self.foreign_abi.clone();
            }
        }
        visit::visit_foreign_item_fn(self, node);
    }

    fn visit_item_fn(&mut self, node: &'ast ItemFn) {
        if !test_only(&node.attrs) {
            let owner = self.add(
                if node.sig.abi.is_some() {
                    "ffi_function"
                } else if node.sig.constness.is_some() {
                    "const_fn"
                } else {
                    "function"
                },
                node.sig.ident.to_string(),
                &node.attrs,
            );
            self.entries[owner].owner = Some(owner);
            self.entries[owner].outer_trace_macro =
                outer_trace_macro(&node.block, &node.sig.ident.to_string());
            self.entries[owner].outer_trace_wrapper =
                outer_trace_wrapper(&node.block, &node.sig.ident.to_string());
            if let (Some(abi), Some(entry)) = (&node.sig.abi, self.entries.last_mut()) {
                entry.abi = Some(
                    abi.name
                        .as_ref()
                        .map_or_else(|| "C".into(), |name| name.value()),
                );
            }
            self.enter_owner(owner, node.sig.ident.to_string(), &node.attrs, |this| {
                visit::visit_item_fn(this, node)
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CompactLink, Inventory, Visit, annotate_instrumentation, annotate_reviews,
        build_compact_view, is_trace_function_hint, is_trace_macro_hint, mechanical_exception_hint,
        outer_trace_macro, outer_trace_wrapper, parse_id_registry, parse_review_manifest,
        registry_ids_for_keys, structural_keys,
    };
    use serde_json::{Value, json};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_EVIDENCE_REPO: AtomicUsize = AtomicUsize::new(0);

    struct EvidenceRepo(PathBuf);

    /// Creates and inspects a synthetic repository for evidence validation.
    impl EvidenceRepo {
        fn new() -> Self {
            let id = NEXT_EVIDENCE_REPO.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "sanikey-log-inventory-review-{}-{id}",
                std::process::id()
            ));
            fs::create_dir_all(path.join("tests")).expect("directory prova evidenza");
            fs::write(path.join("tests/evidence.rs"), b"evidence fixture v1\n")
                .expect("fixture evidenza sintetica");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    /// Removes the synthetic repository after each evidence-validation test.
    impl Drop for EvidenceRepo {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn review_record(id: &str, status: &str, evidence: &str, rationale: Option<&str>) -> Value {
        let mut record = json!({
            "id": id,
            "status": status,
            "evidence": evidence,
            "evidence_file": "tests/evidence.rs",
        });
        if let Some(rationale) = rationale {
            record["rationale"] = json!(rationale);
        }
        record
    }

    /// Convert legacy-shaped test fixtures into the unified inventory format.
    fn parse_fixture_reviews(
        source: &str,
        entries: &[Value],
        root: &Path,
    ) -> Result<std::collections::HashMap<String, super::ReviewRecord>, String> {
        let fixture: Value = serde_json::from_str(source).map_err(|error| error.to_string())?;
        let reviews = fixture["reviews"].as_array().ok_or("reviews mancanti")?;
        let mut combined = Vec::new();
        for review in reviews {
            let id = review["id"].as_str().ok_or("ID review mancante")?;
            let mut entry = entries
                .iter()
                .find(|entry| entry["id"] == id)
                .cloned()
                .ok_or("ID obsoleto o sconosciuto")?;
            entry["review"] = review.clone();
            combined.push(entry);
        }
        parse_review_manifest(&json!({"schema": 1, "entries": combined}).to_string(), root)
    }

    fn fixture_entry(scope: &str, name: &str) -> super::Entry {
        super::Entry {
            kind: "function",
            scope: scope.to_string(),
            name: name.to_string(),
            conditions: Vec::new(),
            instrument_attribute: false,
            outer_trace_macro: None,
            outer_trace_wrapper: None,
            abi: None,
            owner: None,
        }
    }

    #[test]
    fn opaque_registry_ids_match_structural_keys_and_ignore_adjacent_entries() {
        let entries = [fixture_entry("", "alpha"), fixture_entry("", "beta")];
        let keys = structural_keys("crates/example/src/lib.rs", &entries);
        let registry = parse_id_registry(
            r#"{
                "schema": 1,
                "next_id": 3,
                "entries": [
                    {"id":"T000001","file":"crates/example/src/lib.rs","scope":"","kind":"function","name":"alpha","conditions":[],"occurrence":0},
                    {"id":"T000002","file":"crates/example/src/lib.rs","scope":"","kind":"function","name":"beta","conditions":[],"occurrence":0}
                ]
            }"#,
        )
        .unwrap();
        assert_eq!(
            registry_ids_for_keys(&keys, Some(&registry)),
            [Some("T000001".into()), Some("T000002".into())]
        );

        let with_adjacent_entry = [
            fixture_entry("", "new_before"),
            fixture_entry("", "alpha"),
            fixture_entry("", "beta"),
        ];
        let shifted_keys = structural_keys("crates/example/src/lib.rs", &with_adjacent_entry);
        assert_eq!(
            registry_ids_for_keys(&shifted_keys, Some(&registry)),
            [None, Some("T000001".into()), Some("T000002".into())]
        );
    }

    #[test]
    fn duplicate_structural_entries_use_occurrence_and_registry_rejects_collisions() {
        let entries = [fixture_entry("", "same"), fixture_entry("", "same")];
        let keys = structural_keys("crates/example/src/lib.rs", &entries);
        assert_eq!(keys[0].occurrence, 0);
        assert_eq!(keys[1].occurrence, 1);

        let duplicate_key = r#"{"schema":1,"next_id":2,"entries":[
            {"id":"T000001","file":"a.rs","scope":"","kind":"function","name":"same","conditions":[],"occurrence":0},
            {"id":"T000002","file":"a.rs","scope":"","kind":"function","name":"same","conditions":[],"occurrence":0}
        ]}"#;
        assert!(
            parse_id_registry(duplicate_key)
                .unwrap_err()
                .contains("chiave strutturale duplicata")
        );

        let duplicate_id = r#"{"schema":1,"next_id":2,"entries":[
            {"id":"T000001","file":"a.rs","scope":"","kind":"function","name":"one","conditions":[],"occurrence":0},
            {"id":"T000001","file":"a.rs","scope":"","kind":"function","name":"two","conditions":[],"occurrence":0}
        ]}"#;
        assert!(
            parse_id_registry(duplicate_id)
                .unwrap_err()
                .contains("ID duplicato")
        );
    }

    #[test]
    fn methods_on_different_impl_self_types_have_distinct_scopes() {
        let file = syn::parse_file(
            "impl<T> Container<T> { fn inspect(&self) {} } impl Container<u32> { fn inspect(&self) {} }",
        )
        .unwrap();
        let mut inventory = Inventory::default();
        inventory.visit_file(&file);
        let methods: Vec<_> = inventory
            .entries
            .iter()
            .filter(|entry| entry.name == "inspect")
            .map(|entry| entry.scope.clone())
            .collect();
        assert_eq!(methods.len(), 2);
        assert_ne!(methods[0], methods[1]);
    }

    #[test]
    fn recognizes_only_trace_macro_name_hints() {
        assert!(is_trace_macro_hint("crate::logging::trace_build_call"));
        assert!(!is_trace_macro_hint("trace_current"));
        assert!(!is_trace_macro_hint("some_other_call"));
        assert!(is_trace_function_hint("trace_export_operation"));
        assert!(!is_trace_function_hint("trace_sensitive_text"));
    }

    #[test]
    fn compact_ownership_partitions_entries_by_nearest_symbol_and_keeps_orphans() {
        let file = syn::parse_file(
            r#"
            macro_rules! file_macro { () => {} }
            fn duplicate() {
                let _outer = || {
                    trace_core_call!("inner closure macro");
                    let _nested = || {};
                };
                fn nested() { trace_core_call!("nested function macro"); }
            }
            impl Example {
                fn duplicate(&self) { trace_core_call!("method macro"); }
            }
        "#,
        )
        .unwrap();
        let mut inventory = Inventory::default();
        inventory.visit_file(&file);

        let mut ids = Vec::new();
        for (ordinal, entry) in inventory.entries.iter().enumerate() {
            ids.push(format!("fixture.rs#{}:{ordinal}", "a".repeat(64)));
            if !matches!(
                entry.kind,
                "closure" | "macro_invocation" | "macro_definition"
            ) {
                assert_eq!(
                    entry.owner,
                    Some(ordinal),
                    "symbol {} owns itself",
                    entry.name
                );
            }
        }
        let links: Vec<CompactLink> = inventory
            .entries
            .iter()
            .enumerate()
            .map(|(ordinal, entry)| CompactLink {
                id: ids[ordinal].clone(),
                file: "fixture.rs".into(),
                ordinal,
                owner_id: entry.owner.map(|owner| ids[owner].clone()),
            })
            .collect();
        let statuses = ["unreviewed", "covered", "exception"];
        let entries: Vec<Value> = inventory
            .entries
            .iter()
            .enumerate()
            .map(|(ordinal, entry)| {
                json!({
                    "id": ids[ordinal],
                    "file": "fixture.rs",
                    "kind": entry.kind,
                    "scope": entry.scope,
                    "name": entry.name,
                    "coverage": {"status": statuses[ordinal % statuses.len()]},
                })
            })
            .collect();
        let compact = build_compact_view(&entries, &links);
        let groups = compact["groups"].as_array().unwrap();
        let mut members = Vec::new();
        for group in groups {
            for member in group["members"].as_array().unwrap() {
                members.push(member.as_str().unwrap());
            }
            let tally_sum: usize = ["unreviewed", "covered", "exception"]
                .iter()
                .map(|status| group["states"][status].as_u64().unwrap() as usize)
                .sum();
            assert_eq!(tally_sum, group["members"].as_array().unwrap().len());
        }
        members.sort_unstable();
        let mut expected = ids.iter().map(String::as_str).collect::<Vec<_>>();
        expected.sort_unstable();
        assert_eq!(
            members, expected,
            "every entry belongs to exactly one group"
        );
        assert_eq!(compact, build_compact_view(&entries, &links));
        for status in ["unreviewed", "covered", "exception"] {
            let expected_total = entries
                .iter()
                .filter(|entry| entry["coverage"]["status"] == status)
                .count();
            let compact_total: usize = groups
                .iter()
                .map(|group| group["states"][status].as_u64().unwrap() as usize)
                .sum();
            assert_eq!(compact_total, expected_total);
        }

        let owner_for = |name: &str, kind: &str| {
            let owner_index = inventory
                .entries
                .iter()
                .position(|entry| entry.name == name && entry.kind == kind)
                .unwrap();
            ids[owner_index].as_str()
        };
        for (index, entry) in inventory.entries.iter().enumerate() {
            match (entry.kind, entry.scope.as_str()) {
                ("closure", "duplicate") => assert_eq!(
                    links[index].owner_id.as_deref(),
                    Some(owner_for("duplicate", "function"))
                ),
                ("macro_invocation", "duplicate") => assert_eq!(
                    links[index].owner_id.as_deref(),
                    Some(owner_for("duplicate", "function"))
                ),
                ("closure", "duplicate::nested") | ("macro_invocation", "duplicate::nested") => {
                    assert_eq!(
                        links[index].owner_id.as_deref(),
                        Some(owner_for("nested", "function"))
                    )
                }
                ("macro_invocation", "Example::duplicate") => assert_eq!(
                    links[index].owner_id.as_deref(),
                    Some(owner_for("duplicate", "method"))
                ),
                ("macro_definition", "") => assert_eq!(links[index].owner_id, None),
                _ => {}
            }
        }
        let duplicate_owner_ids: Vec<&str> = groups
            .iter()
            .filter(|group| {
                group["owner"]["type"] == "symbol" && group["owner"]["name"] == "duplicate"
            })
            .map(|group| group["owner"]["id"].as_str().unwrap())
            .collect();
        assert_eq!(duplicate_owner_ids.len(), 2);
        assert_ne!(duplicate_owner_ids[0], duplicate_owner_ids[1]);
        let orphan = groups
            .iter()
            .find(|group| group["owner"]["type"] == "file")
            .unwrap();
        assert_eq!(orphan["members"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn inventories_functions_methods_and_closures_without_test_modules() {
        let file = syn::parse_file(
            r#"
            fn work() { let _callback = || 1; }
            impl Example { fn method(&self) {} const fn constant() {} }
            #[cfg(test)] mod tests { fn hidden() {} }
        "#,
        )
        .unwrap();
        let mut inventory = Inventory::default();
        inventory.visit_file(&file);
        let entries: Vec<_> = inventory
            .entries
            .iter()
            .map(|entry| (entry.kind, entry.name.as_str()))
            .collect();
        assert_eq!(
            entries,
            [
                ("function", "work"),
                ("closure", "<closure>"),
                ("method", "method"),
                ("const_method", "constant")
            ]
        );
    }

    #[test]
    fn coverage_defaults_to_unreviewed_and_mechanical_cases_are_only_hints() {
        let file = syn::parse_file(
            r#"
            #[tracing::instrument]
            fn instrument_attribute_is_not_proof() {}
            fn wrapper_hint_is_not_proof() { trace_core_call!("entry"); }
            const fn compile_time_only() {}
            impl Example {
                const fn constant_method() {}
                fn ordinary_method(&self) {}
            }
            trait Service { fn declaration(&self); }
        "#,
        )
        .unwrap();
        let mut inventory = Inventory::default();
        inventory.visit_file(&file);

        let instrumented = inventory
            .entries
            .iter()
            .find(|entry| {
                entry.name == "instrument_attribute_is_not_proof" && entry.kind == "function"
            })
            .unwrap();
        assert!(instrumented.instrument_attribute);
        assert_eq!(mechanical_exception_hint("function"), None);
        assert!(mechanical_exception_hint("const_fn").is_some());
        assert!(mechanical_exception_hint("const_method").is_some());
        assert!(mechanical_exception_hint("trait_declaration").is_some());
        assert_eq!(mechanical_exception_hint("trait_default"), None);

        let entries: Vec<Value> = inventory
            .entries
            .iter()
            .enumerate()
            .map(|(ordinal, entry)| {
                json!({
                    "id": format!("fixture.rs#{}:{ordinal}", "a".repeat(64)),
                    "kind": entry.kind,
                    "instrument_attribute": entry.instrument_attribute,
                    "coverage": {"status": "unreviewed"}
                })
            })
            .collect();
        let mut entries = entries;
        annotate_reviews(&mut entries, &std::collections::HashMap::new());
        assert!(
            entries
                .iter()
                .all(|entry| entry["coverage"]["status"] == "unreviewed")
        );
        let const_entry = entries
            .iter()
            .find(|entry| entry["kind"] == "const_fn")
            .unwrap();
        assert!(const_entry["coverage"]["suggested_exception_reason"].is_string());
        let instrumented_entry = entries
            .iter()
            .find(|entry| entry["instrument_attribute"] == true)
            .unwrap();
        assert_eq!(instrumented_entry["coverage"]["status"], "unreviewed");
    }

    #[test]
    fn explicit_covered_outcome_uses_opaque_id_and_changes_coverage_status() {
        let evidence_root = EvidenceRepo::new();
        let id = "T000001";
        let mut entry = json!({"id": id, "kind": "function", "coverage": {"status": "unreviewed"}});
        let records = parse_fixture_reviews(
            &serde_json::to_string(&json!({
                "schema": 3,
                "reviews": [review_record(id, "covered", "test sintetico: file e riga di asserzione", None)]
            }))
            .unwrap(),
            std::slice::from_ref(&entry),
            evidence_root.path(),
        )
        .unwrap();

        annotate_reviews(std::slice::from_mut(&mut entry), &records);
        assert_eq!(entry["coverage"]["status"], "covered");
        assert_eq!(
            entry["coverage"]["evidence"],
            "test sintetico: file e riga di asserzione"
        );
        assert_eq!(entry["coverage"]["evidence_file"], "tests/evidence.rs");
    }

    #[test]
    fn unified_inventory_preserves_embedded_reviews_for_retired_entries() {
        let evidence_root = EvidenceRepo::new();
        let source = json!({
            "schema": 1,
            "entries": [
                {"id":"T000010", "kind":"function", "review": {
                    "status":"covered", "evidence":"synthetic case",
                    "evidence_file":"tests/evidence.rs"
                }},
                {"id":"T000011", "kind":"function"}
            ]
        });
        let records = parse_review_manifest(&source.to_string(), evidence_root.path()).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records["T000010"].evidence, "synthetic case");
    }

    #[test]
    fn instrumentation_and_test_references_are_independent_of_review_status() {
        let inventory = json!({"entries": [
            {"id":"T1", "instrumented":true},
            {"id":"T2", "trace_tests":["tests/trace.rs::synthetic"]},
            {"id":"T3"},
            {"id":"T4", "instrumented":false, "instrumentation_exception":"const API"}
        ]});
        let mut entries = vec![
            json!({"id":"T1", "coverage":{"status":"unreviewed"}}),
            json!({"id":"T2"}),
            json!({"id":"T3"}),
            json!({"id":"T4"}),
        ];
        annotate_instrumentation(&mut entries, &inventory.to_string()).unwrap();
        assert_eq!(entries[0]["instrumented"], true);
        assert_eq!(entries[0]["coverage"]["status"], "unreviewed");
        assert!(entries[0]["trace_tests"].is_null());
        assert!(entries[1]["instrumented"].is_null());
        assert_eq!(entries[1]["trace_tests"][0], "tests/trace.rs::synthetic");
        assert!(entries[2]["instrumented"].is_null());
        assert!(entries[2]["trace_tests"].is_null());
        assert_eq!(entries[3]["instrumentation_exception"], "const API");
        let invalid = json!({"entries":[{"id":"T1", "instrumented":true, "instrumentation_exception":"wrong"}]});
        assert!(annotate_instrumentation(&mut entries, &invalid.to_string()).is_err());
    }

    #[test]
    fn outer_trace_macro_requires_known_wrapper_matching_label_and_entire_body() {
        let parse = |source: &str| syn::parse_str::<syn::ItemFn>(source).unwrap();
        let wrapped = parse(r#"fn work() { trace_pdf_call!("pdf::work", [], || 1, |x| x) }"#);
        assert_eq!(
            outer_trace_macro(&wrapped.block, "work").as_deref(),
            Some("trace_pdf_call: pdf::work")
        );
        let wrong_name = parse(r#"fn work() { trace_pdf_call!("pdf::other", [], || 1, |x| x) }"#);
        assert!(outer_trace_macro(&wrong_name.block, "work").is_none());
        let unknown = parse(r#"fn work() { trace_unknown_call!("pdf::work") }"#);
        assert!(outer_trace_macro(&unknown.block, "work").is_none());
        let partial =
            parse(r#"fn work() { do_work(); trace_pdf_call!("pdf::work", [], || 1, |x| x); }"#);
        assert!(outer_trace_macro(&partial.block, "work").is_none());
    }

    #[test]
    fn outer_trace_wrapper_requires_known_call_matching_label_and_entire_body() {
        let parse = |source: &str| syn::parse_str::<syn::ItemFn>(source).unwrap();
        let wrapped = parse(r#"fn work() { trace_cli_call("cli::work", || vec![], || 1, |x| x) }"#);
        assert_eq!(
            outer_trace_wrapper(&wrapped.block, "work").as_deref(),
            Some("trace_cli_call: cli::work")
        );
        let wrong = parse(r#"fn work() { trace_cli_call("cli::other", || vec![], || 1, |x| x) }"#);
        assert!(outer_trace_wrapper(&wrong.block, "work").is_none());
        let nested = parse(
            r#"fn work() { if ready() { trace_cli_call("cli::work", || vec![], || 1, |x| x); } }"#,
        );
        assert!(outer_trace_wrapper(&nested.block, "work").is_none());
    }

    #[test]
    fn explicit_exception_requires_rationale_and_special_cases_cannot_be_covered() {
        let evidence_root = EvidenceRepo::new();
        let special_id = "T000002";
        let trait_id = "T000003";
        let entries = [
            json!({
                "id": special_id,
                "kind": "const_fn",
                "coverage": {"status": "unreviewed"}
            }),
            json!({
                "id": trait_id,
                "kind": "trait_declaration",
                "coverage": {"status": "unreviewed"}
            }),
        ];
        let record = review_record(
            special_id,
            "exception",
            "firma const verificata nel sorgente",
            Some("non può invocare API di tracing runtime"),
        );
        let records = parse_fixture_reviews(
            &json!({"schema": 3, "reviews": [record]}).to_string(),
            &entries,
            evidence_root.path(),
        )
        .unwrap();
        let mut annotated = entries.clone();
        annotate_reviews(&mut annotated, &records);
        assert_eq!(annotated[0]["coverage"]["status"], "exception");
        assert_eq!(
            annotated[0]["coverage"]["rationale"],
            "non può invocare API di tracing runtime"
        );

        let covered_special = review_record(special_id, "covered", "prova", None);
        assert!(
            parse_fixture_reviews(
                &json!({"schema": 3, "reviews": [covered_special]}).to_string(),
                &entries,
                evidence_root.path(),
            )
            .unwrap_err()
            .contains("richiede esito exception")
        );

        let covered_trait = review_record(trait_id, "covered", "prova", None);
        assert!(
            parse_fixture_reviews(
                &json!({"schema": 3, "reviews": [covered_trait]}).to_string(),
                &entries,
                evidence_root.path(),
            )
            .unwrap_err()
            .contains("richiede esito exception")
        );

        let missing_rationale = review_record(special_id, "exception", "prova", None);
        assert!(
            parse_fixture_reviews(
                &json!({"schema": 3, "reviews": [missing_rationale]}).to_string(),
                &entries,
                evidence_root.path(),
            )
            .unwrap_err()
            .contains("rationale")
        );
    }

    #[test]
    fn rejects_duplicate_stale_invalid_status_and_missing_evidence() {
        let evidence_root = EvidenceRepo::new();
        let id = "T000004";
        let entry = json!({"id": id});
        let entries = [entry];
        let valid = review_record(id, "covered", "fixture sintetica e asserzione test", None);
        let manifest = |reviews: Vec<Value>| json!({"schema": 3, "reviews": reviews});

        assert!(
            parse_fixture_reviews(
                &manifest(vec![valid.clone(), valid.clone()]).to_string(),
                &entries,
                evidence_root.path(),
            )
            .unwrap_err()
            .contains("duplicato")
        );
        assert!(
            parse_fixture_reviews(
                &manifest(vec![
                    json!({"id":"T999999","status":"covered","evidence":"x"})
                ])
                .to_string(),
                &entries,
                evidence_root.path(),
            )
            .unwrap_err()
            .contains("obsoleto")
        );

        let mut invalid_status = valid.clone();
        invalid_status["status"] = json!("reviewed");
        assert!(
            parse_fixture_reviews(
                &manifest(vec![invalid_status]).to_string(),
                &entries,
                evidence_root.path(),
            )
            .unwrap_err()
            .contains("covered oppure exception")
        );

        let mut no_evidence = valid.clone();
        no_evidence["evidence"] = json!("  ");
        assert!(
            parse_fixture_reviews(
                &manifest(vec![no_evidence]).to_string(),
                &entries,
                evidence_root.path(),
            )
            .unwrap_err()
            .contains("evidence")
        );
    }

    #[test]
    fn rejects_absolute_parent_missing_and_changed_evidence_files_only_when_absent() {
        let evidence_root = EvidenceRepo::new();
        let id = "T000005";
        let entries = [json!({"id": id, "kind": "function"})];
        let valid = review_record(id, "covered", "fixture locale verificata", None);
        let manifest = |review: Value| json!({"schema": 3, "reviews": [review]});

        assert!(
            parse_fixture_reviews(
                &manifest(valid.clone()).to_string(),
                &entries,
                evidence_root.path(),
            )
            .is_ok()
        );

        let mut absolute = valid.clone();
        absolute["evidence_file"] = json!(evidence_root.0.join("tests/evidence.rs"));
        assert!(
            parse_fixture_reviews(
                &manifest(absolute).to_string(),
                &entries,
                evidence_root.path(),
            )
            .unwrap_err()
            .contains("relativo")
        );

        let mut parent = valid.clone();
        parent["evidence_file"] = json!("../tests/evidence.rs");
        assert!(
            parse_fixture_reviews(
                &manifest(parent).to_string(),
                &entries,
                evidence_root.path(),
            )
            .unwrap_err()
            .contains("componenti parent")
        );

        let mut missing = valid.clone();
        missing["evidence_file"] = json!("tests/missing.rs");
        assert!(
            parse_fixture_reviews(
                &manifest(missing).to_string(),
                &entries,
                evidence_root.path(),
            )
            .unwrap_err()
            .contains("mancante")
        );

        fs::write(
            evidence_root.0.join("tests/evidence.rs"),
            b"evidence fixture v2\n",
        )
        .expect("modifica evidenza sintetica");
        assert!(
            parse_fixture_reviews(&manifest(valid).to_string(), &entries, evidence_root.path(),)
                .is_ok()
        );
    }

    #[test]
    fn preserves_identity_context_conditions_macros_traits_and_ffi_boundaries() {
        let file = syn::parse_file(
            r#"
            #[cfg(feature = "desktop")]
            mod ui {
                macro_rules! make { () => { fn generated() {} } }
                make!();
                #[cfg(any(test, windows))] fn supported_on_test_or_windows() {}
                #[cfg(all(unix, feature = "native"))] fn native() { trace_current("entry"); }
                fn wrapped() { trace_cli_call("entry"); }
                trait Service { fn declared(&self); fn defaulted(&self) {} }
                impl Service for Device { fn declared(&self) {} }
                extern "C" { pub fn host_callback(value: i32) -> i32; }
                extern "system" fn exported() {}
                #[cfg(test)] fn test_only() {}
                #[cfg(all(test, unix))] fn unix_test_only() {}
                #[cfg_attr(test, cfg(test))] fn attr_test_only() {}
            }
            "#,
        )
        .unwrap();
        let mut inventory = Inventory::default();
        inventory.visit_file(&file);

        let get = |name: &str, kind: &str| {
            inventory
                .entries
                .iter()
                .find(|entry| entry.name == name && entry.kind == kind)
                .unwrap()
        };
        assert_eq!(get("native", "function").conditions.len(), 2);
        assert!(
            get("supported_on_test_or_windows", "function")
                .conditions
                .iter()
                .any(|condition| condition.contains("windows"))
        );
        assert!(
            get("declared", "trait_declaration")
                .scope
                .ends_with("Service")
        );
        assert_eq!(get("defaulted", "trait_default").kind, "trait_default");
        assert_eq!(
            get("host_callback", "ffi_declaration").abi.as_deref(),
            Some("C")
        );
        assert_eq!(
            get("exported", "ffi_function").abi.as_deref(),
            Some("system")
        );
        assert!(
            inventory
                .entries
                .iter()
                .any(|entry| entry.kind == "macro_invocation" && entry.name == "make")
        );
        assert_eq!(inventory.opaque_macros.len(), 2);
        assert_eq!(inventory.trace_current_sites, ["ui::native"]);
        assert_eq!(
            inventory.trace_function_sites,
            [("ui::wrapped".into(), "trace_cli_call".into())]
        );
        assert!(
            !inventory
                .entries
                .iter()
                .any(|entry| matches!(entry.name.as_str(), "test_only" | "unix_test_only"))
        );
        assert!(
            inventory
                .entries
                .iter()
                .any(|entry| entry.name == "attr_test_only")
        );
    }
}
