//! Multi-frame tests for configuration-editor actions driven through egui.

use crate::DesktopApp;
use crate::config_editor::{ConfigEditorOutcome, ConfigEditorState};
use crate::settings::Settings;
use eframe::egui::{self, accesskit};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const SCREEN: egui::Vec2 = egui::vec2(1280.0, 1800.0);

/// Directory temporanea con file sintetici per i test multi-frame dell'editor.
struct Fixture(PathBuf);

/// Prepara percorsi e profili usati dalle interazioni UI simulate.
impl Fixture {
    fn new() -> Self {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("orologio successivo all'epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "sanikey-config-editor-ui-{}-{nonce}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(path.join("source")).expect("documenti sintetici");
        fs::create_dir_all(path.join("metadata")).expect("metadata sintetici");
        fs::create_dir_all(path.join("build")).expect("build sintetica");
        Self(path)
    }

    fn accounts_path(&self) -> PathBuf {
        self.0.join("accounts.toml")
    }

    fn accounts_text(&self, display_name: &str) -> String {
        format!(
            "[global]\nconfig_version = 1\n[[person]]\nid = \"synthetic-patient\"\ndisplay_name = \"{display_name}\"\nsource_documents = \"{}\"\nmetadata_directory = \"{}\"\nlocal_build = \"{}\"\nusb_uuid = \"1A2B-3C4D\"\nenabled = true\n",
            self.0.join("source").display(),
            self.0.join("metadata").display(),
            self.0.join("build").display(),
        )
    }
}

/// Elimina gli artefatti temporanei creati dal fixture.
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn frame(
    editor: &mut ConfigEditorState,
    context: &egui::Context,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
            events,
            ..Default::default()
        },
        |ui| {
            let mut capture_failed = false;
            editor.show(
                ui,
                &Settings::default(),
                false,
                false,
                None,
                &mut capture_failed,
            );
        },
    )
}

fn click_position(editor: &mut ConfigEditorState, context: &egui::Context, position: egui::Pos2) {
    for event in [
        egui::Event::PointerMoved(position),
        egui::Event::PointerButton {
            pos: position,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
        egui::Event::PointerButton {
            pos: position,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    ] {
        frame(editor, context, vec![event]).drop_without_applying_deltas();
    }
}

fn click_text(editor: &mut ConfigEditorState, context: &egui::Context, label: &str) {
    let output = frame(editor, context, Vec::new());
    let position = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::epaint::Shape::Text(text)
                if text.galley.text() == label
                    || text.galley.text().starts_with(&format!("{label} · ")) =>
            {
                Some(text.visual_bounding_rect().center())
            }
            _ => None,
        });
    let visible = position.is_none().then(|| visible_text(&output));
    output.drop_without_applying_deltas();
    let position = position.unwrap_or_else(|| {
        panic!(
            "testo UI non renderizzato: {label}; visibili: {:?}",
            visible.unwrap_or_default()
        )
    });
    click_position(editor, context, position);
}

fn visible_text(output: &egui::FullOutput) -> Vec<String> {
    output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

fn app_frame(
    app: &mut DesktopApp,
    context: &egui::Context,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
            events,
            ..Default::default()
        },
        |ui| app.show_configuration_editor(ui, false),
    )
}

fn click_app_position(app: &mut DesktopApp, context: &egui::Context, position: egui::Pos2) {
    for event in [
        egui::Event::PointerMoved(position),
        egui::Event::PointerButton {
            pos: position,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
        egui::Event::PointerButton {
            pos: position,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    ] {
        app_frame(app, context, vec![event]).drop_without_applying_deltas();
    }
}

fn click_app_text(app: &mut DesktopApp, context: &egui::Context, label: &str) {
    let output = app_frame(app, context, Vec::new());
    let position = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::epaint::Shape::Text(text)
                if text.galley.text() == label
                    || text.galley.text().starts_with(&format!("{label} · ")) =>
            {
                Some(text.visual_bounding_rect().center())
            }
            _ => None,
        });
    let visible = position.is_none().then(|| visible_text(&output));
    output.drop_without_applying_deltas();
    let position = position.unwrap_or_else(|| {
        panic!(
            "testo UI dell'app non renderizzato: {label}; visibili: {:?}",
            visible.unwrap_or_default()
        )
    });
    click_app_position(app, context, position);
}

fn input_node_id(
    editor: &mut ConfigEditorState,
    context: &egui::Context,
    matches: impl Fn(&accesskit::Node) -> bool,
) -> accesskit::NodeId {
    let output = frame(editor, context, Vec::new());
    let tree = output
        .platform_output
        .accesskit_update
        .as_ref()
        .expect("albero AccessKit dell'editor");
    let node_id = tree
        .nodes
        .iter()
        .find(|(_, node)| matches(node))
        .map(|(node_id, _)| *node_id)
        .expect("campo testo accessibile");
    output.drop_without_applying_deltas();
    node_id
}

fn text_y(output: &egui::FullOutput, label: &str) -> f32 {
    output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::epaint::Shape::Text(text) if text.galley.text() == label => {
                Some(text.visual_bounding_rect().center().y)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("testo UI non renderizzato: {label}"))
}

fn input_node_id_below(
    editor: &mut ConfigEditorState,
    context: &egui::Context,
    anchor: &str,
    matches: impl Fn(&accesskit::Node) -> bool,
) -> accesskit::NodeId {
    let output = frame(editor, context, Vec::new());
    let anchor_y = text_y(&output, anchor);
    let node_id = output
        .platform_output
        .accesskit_update
        .as_ref()
        .and_then(|tree| {
            tree.nodes
                .iter()
                .filter(|(_, node)| matches(node))
                .filter_map(|(node_id, node)| {
                    node.bounds().map(|bounds| (*node_id, bounds.y0 as f32))
                })
                .filter(|(_, y)| *y > anchor_y)
                .min_by(|left, right| left.1.total_cmp(&right.1))
                .map(|(node_id, _)| node_id)
        })
        .expect("campo accessibile sotto la sezione scelta");
    output.drop_without_applying_deltas();
    node_id
}

fn click_accesskit_node_below(
    editor: &mut ConfigEditorState,
    context: &egui::Context,
    anchor: &str,
    matches: impl Fn(&accesskit::Node) -> bool,
) {
    let output = frame(editor, context, Vec::new());
    let anchor_y = text_y(&output, anchor);
    let target_node = output
        .platform_output
        .accesskit_update
        .as_ref()
        .and_then(|tree| {
            tree.nodes
                .iter()
                .filter(|(_, node)| matches(node))
                .filter_map(|(node_id, node)| {
                    node.bounds().map(|bounds| (*node_id, bounds.y0 as f32))
                })
                .filter(|(_, y)| *y > anchor_y)
                .min_by(|left, right| left.1.total_cmp(&right.1))
                .map(|(node_id, _)| node_id)
        })
        .expect("controllo accessibile sotto la sezione scelta");
    output.drop_without_applying_deltas();
    frame(
        editor,
        context,
        vec![egui::Event::AccessKitActionRequest(
            accesskit::ActionRequest {
                action: accesskit::Action::Click,
                target_tree: accesskit::TreeId::ROOT,
                target_node,
                data: None,
            },
        )],
    )
    .drop_without_applying_deltas();
}

fn click_text_below(
    editor: &mut ConfigEditorState,
    context: &egui::Context,
    label: &str,
    anchor: &str,
) {
    let output = frame(editor, context, Vec::new());
    let anchor_y = text_y(&output, anchor);
    let position = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::epaint::Shape::Text(text) if text.galley.text() == label => {
                let rect = text.visual_bounding_rect();
                (rect.center().y > anchor_y).then_some((rect.center().y, rect.center()))
            }
            _ => None,
        })
        .min_by(|left, right| left.0.total_cmp(&right.0))
        .map(|(_, position)| position)
        .unwrap_or_else(|| panic!("testo UI non renderizzato sotto {anchor}: {label}"));
    output.drop_without_applying_deltas();
    click_position(editor, context, position);
}

fn replace_text(
    editor: &mut ConfigEditorState,
    context: &egui::Context,
    matches: impl Fn(&accesskit::Node) -> bool,
    text: &str,
) {
    let target_node = input_node_id(editor, context, matches);
    replace_node_text(editor, context, target_node, text);
}

fn replace_node_text(
    editor: &mut ConfigEditorState,
    context: &egui::Context,
    target_node: accesskit::NodeId,
    text: &str,
) {
    frame(
        editor,
        context,
        vec![egui::Event::AccessKitActionRequest(
            accesskit::ActionRequest {
                action: accesskit::Action::SetValue,
                target_tree: accesskit::TreeId::ROOT,
                target_node,
                data: Some(accesskit::ActionData::Value(text.into())),
            },
        )],
    )
    .drop_without_applying_deltas();
}

fn replace_multiline(editor: &mut ConfigEditorState, context: &egui::Context, text: &str) {
    replace_text(
        editor,
        context,
        |node| {
            node.role() == accesskit::Role::TextInput
                && node
                    .value()
                    .is_some_and(|value| value.contains("config_version"))
        },
        text,
    );
    let output = frame(editor, context, Vec::new());
    let rendered = visible_text(&output);
    output.drop_without_applying_deltas();
    assert!(
        rendered.iter().any(|visible| visible.contains("malformed"))
            || rendered
                .iter()
                .any(|visible| visible.contains("config_version = -"))
            || rendered
                .iter()
                .any(|visible| visible.contains("Updated synthetic patient")),
        "il testo TOML non è comparso nel campo: {rendered:?}"
    );
}

fn replace_placeholder_below(
    editor: &mut ConfigEditorState,
    context: &egui::Context,
    anchor: &str,
    placeholder: &str,
    text: &str,
) {
    let target_node = input_node_id_below(editor, context, anchor, |node| {
        node.role() == accesskit::Role::TextInput && node.placeholder() == Some(placeholder)
    });
    replace_node_text(editor, context, target_node, text);
    let output = frame(editor, context, Vec::new());
    let rendered = visible_text(&output);
    output.drop_without_applying_deltas();
    assert!(
        rendered.iter().any(|visible| visible.contains(text)),
        "il valore {text:?} non è comparso sotto {anchor}: {rendered:?}"
    );
}

fn replace_text_below(
    editor: &mut ConfigEditorState,
    context: &egui::Context,
    anchor: &str,
    text: &str,
) {
    let output = frame(editor, context, Vec::new());
    let anchor_y = text_y(&output, anchor);
    let node_id = output
        .platform_output
        .accesskit_update
        .as_ref()
        .and_then(|tree| {
            tree.nodes
                .iter()
                .filter(|(_, node)| node.role() == accesskit::Role::TextInput)
                .filter_map(|(id, node)| node.bounds().map(|bounds| (*id, bounds.y0 as f32)))
                .filter(|(_, y)| *y >= anchor_y - 16.0)
                .min_by(|left, right| left.1.total_cmp(&right.1))
                .map(|(id, _)| id)
        })
        .expect("campo sintetico dopo la label");
    output.drop_without_applying_deltas();
    replace_node_text(editor, context, node_id, text);
}

#[test]
fn invalid_draft_save_recovery_correction_and_apply_use_the_visible_controls() {
    let fixture = Fixture::new();
    let path = fixture.accounts_path();
    let original = fixture.accounts_text("Synthetic patient");
    fs::write(&path, &original).expect("profilo sintetico");

    let context = egui::Context::default();
    context.enable_accesskit();
    let mut editor = ConfigEditorState::open_accounts_path(&path).expect("editor account");

    click_text(&mut editor, &context, "TOML avanzato");
    let invalid = format!("{original}\nmalformed = \"unterminated");
    replace_multiline(&mut editor, &context, &invalid);
    click_text(&mut editor, &context, "Salva bozza privata");
    assert_eq!(fs::read_to_string(&path).expect("file attivo"), original);

    drop(editor);
    let mut recovered = ConfigEditorState::open_accounts_path(&path).expect("editor riaperto");
    click_text(&mut recovered, &context, "TOML avanzato");
    click_text(&mut recovered, &context, "Ripristina bozza");
    let invalid_frame = frame(&mut recovered, &context, Vec::new());
    let invalid_is_reported = visible_text(&invalid_frame)
        .iter()
        .any(|text| text.contains("Sintassi TOML non valida"));
    invalid_frame.drop_without_applying_deltas();
    assert!(
        invalid_is_reported,
        "il draft invalido ripristinato va segnalato"
    );
    assert_eq!(
        fs::read_to_string(&path).expect("file ancora attivo"),
        original
    );

    let corrected = fixture.accounts_text("Updated synthetic patient");
    replace_multiline(&mut recovered, &context, &corrected);
    click_text(&mut recovered, &context, "Applica");

    assert_eq!(
        recovered.outcome(),
        ConfigEditorOutcome::ReloadRequired,
        "esito UI: {:?}",
        {
            let output = frame(&mut recovered, &context, Vec::new());
            let visible = visible_text(&output);
            output.drop_without_applying_deltas();
            visible
        }
    );
    assert_eq!(
        fs::read_to_string(&path).expect("account applicato"),
        corrected
    );
}

#[test]
fn incomplete_integer_blocks_apply_and_can_be_saved_and_restored() {
    let fixture = Fixture::new();
    let path = fixture.accounts_path();
    let original = fixture.accounts_text("Synthetic patient");
    fs::write(&path, &original).expect("profilo sintetico");

    let context = egui::Context::default();
    context.style_mut_of(egui::Theme::Light, |style| style.animation_time = 0.0);
    context.style_mut_of(egui::Theme::Dark, |style| style.animation_time = 0.0);
    context.enable_accesskit();
    let mut editor = ConfigEditorState::open_accounts_path(&path).expect("editor account");
    click_text(&mut editor, &context, "Sezione global");

    let integer = input_node_id_below(&mut editor, &context, "Sezione global", |node| {
        node.role() == accesskit::Role::TextInput && node.value() == Some("1")
    });
    replace_node_text(&mut editor, &context, integer, "-");

    let pending = frame(&mut editor, &context, Vec::new());
    let pending_text = visible_text(&pending);
    pending.drop_without_applying_deltas();
    assert!(
        pending_text
            .iter()
            .any(|text| text.contains("numero intero valido")),
        "errore per il campo intero incompleto: {pending_text:?}"
    );
    assert!(
        pending_text
            .iter()
            .any(|text| text.contains("campi numerici")),
        "prerequisito visibile mentre il campo è incompleto: {pending_text:?}"
    );

    // L'azione è visibile, ma disabilitata finché il buffer incompleto esiste.
    click_text(&mut editor, &context, "Applica");
    assert_eq!(editor.outcome(), ConfigEditorOutcome::Unchanged);
    assert_eq!(fs::read_to_string(&path).expect("file attivo"), original);

    click_text(&mut editor, &context, "Salva bozza privata");
    let materialized = frame(&mut editor, &context, Vec::new());
    let materialized_text = visible_text(&materialized);
    materialized.drop_without_applying_deltas();
    assert!(
        materialized_text
            .iter()
            .any(|text| text.contains("Sintassi TOML non valida")),
        "il token intero incompleto deve restare recuperabile in TOML avanzato: {materialized_text:?}"
    );
    assert_eq!(fs::read_to_string(&path).expect("file attivo"), original);

    drop(editor);
    let mut recovered = ConfigEditorState::open_accounts_path(&path).expect("editor riaperto");
    click_text(&mut recovered, &context, "TOML avanzato");
    click_text(&mut recovered, &context, "Ripristina bozza");
    let restored = frame(&mut recovered, &context, Vec::new());
    let restored_text = visible_text(&restored);
    restored.drop_without_applying_deltas();
    assert!(
        restored_text
            .iter()
            .any(|text| text.contains("Sintassi TOML non valida")),
        "la bozza invalida salvata va recuperata: {restored_text:?}"
    );
    assert_eq!(fs::read_to_string(&path).expect("file attivo"), original);
}

#[test]
fn partially_typed_datetime_buffer_survives_multiple_frames() {
    let fixture = Fixture::new();
    let path = fixture.accounts_path();
    // La data/ora è sintassi TOML valida, anche se config_version richiede un intero.
    // Questo porta il campo Datetime nel form guidato senza mutare il file attivo.
    let original = fixture.accounts_text("Synthetic patient").replace(
        "config_version = 1",
        "config_version = 1979-05-27T07:32:00Z",
    );
    fs::write(&path, &original).expect("profilo sintetico con data/ora");

    let context = egui::Context::default();
    context.style_mut_of(egui::Theme::Light, |style| style.animation_time = 0.0);
    context.style_mut_of(egui::Theme::Dark, |style| style.animation_time = 0.0);
    context.enable_accesskit();
    let mut editor = ConfigEditorState::open_accounts_path(&path).expect("editor account");
    click_text(&mut editor, &context, "Sezione global");

    let datetime = input_node_id_below(&mut editor, &context, "Sezione global", |node| {
        node.role() == accesskit::Role::TextInput && node.value() == Some("1979-05-27T07:32:00Z")
    });
    replace_node_text(&mut editor, &context, datetime, "1979-05-27T07:");

    let first = frame(&mut editor, &context, Vec::new());
    let first_text = visible_text(&first);
    first.drop_without_applying_deltas();
    assert!(
        first_text
            .iter()
            .any(|text| text.contains("data/ora TOML valida")),
        "diagnostica per data/ora incompleta: {first_text:?}"
    );

    let persisted_buffer = input_node_id_below(&mut editor, &context, "Sezione global", |node| {
        node.role() == accesskit::Role::TextInput && node.value() == Some("1979-05-27T07:")
    });
    let _ = persisted_buffer;
    for _ in 0..2 {
        let next = frame(&mut editor, &context, Vec::new());
        let visible = visible_text(&next);
        next.drop_without_applying_deltas();
        assert!(
            visible
                .iter()
                .any(|text| text.contains("data/ora TOML valida")),
            "il campo incompleto resta segnalato sui frame successivi: {visible:?}"
        );
    }
    assert_eq!(fs::read_to_string(&path).expect("file attivo"), original);
    assert_eq!(editor.outcome(), ConfigEditorOutcome::Unchanged);
}

#[test]
fn reset_discards_pending_integer_buffer_and_restores_active_value() {
    let fixture = Fixture::new();
    let path = fixture.accounts_path();
    let original = fixture.accounts_text("Synthetic patient");
    fs::write(&path, &original).expect("profilo sintetico");

    let context = egui::Context::default();
    context.style_mut_of(egui::Theme::Light, |style| style.animation_time = 0.0);
    context.style_mut_of(egui::Theme::Dark, |style| style.animation_time = 0.0);
    context.enable_accesskit();
    let mut editor = ConfigEditorState::open_accounts_path(&path).expect("editor account");
    click_text(&mut editor, &context, "Sezione global");

    let integer = input_node_id_below(&mut editor, &context, "Sezione global", |node| {
        node.role() == accesskit::Role::TextInput && node.value() == Some("1")
    });
    replace_node_text(&mut editor, &context, integer, "-");
    let pending = frame(&mut editor, &context, Vec::new());
    assert!(
        visible_text(&pending)
            .iter()
            .any(|text| text.contains("numero intero valido")),
        "il valore parziale deve essere visibile prima del reset"
    );
    pending.drop_without_applying_deltas();

    click_text(&mut editor, &context, "Scarta modifiche in memoria");
    input_node_id_below(&mut editor, &context, "Sezione global", |node| {
        node.role() == accesskit::Role::TextInput && node.value() == Some("1")
    });
    for _ in 0..2 {
        let reset = frame(&mut editor, &context, Vec::new());
        let visible = visible_text(&reset);
        reset.drop_without_applying_deltas();
        assert!(
            !visible
                .iter()
                .any(|text| text.contains("numero intero valido")),
            "il reset deve eliminare diagnostica e valore pendente: {visible:?}"
        );
    }
    assert_eq!(fs::read_to_string(&path).expect("file attivo"), original);
    assert_eq!(editor.outcome(), ConfigEditorOutcome::Unchanged);
}

#[test]
fn selected_medications_file_opens_without_a_second_file_selector() {
    let fixture = Fixture::new();
    let account_path = fixture.accounts_path();
    fs::write(&account_path, fixture.accounts_text("Synthetic patient"))
        .expect("profilo sintetico");
    let medication_path = fixture.0.join("metadata/medications.toml");
    fs::write(
        &medication_path,
        "[[medication]]\nid = 'synthetic'\nname = 'Farmaco sintetico'\n",
    )
    .expect("farmaco sintetico");
    let accounts = sanikey_core::config::load_accounts(&account_path).expect("profilo sintetico");
    let mut editor = ConfigEditorState::open(&accounts, "synthetic-patient").expect("editor");
    assert!(editor.select_document_path(&medication_path));
    let context = egui::Context::default();
    let output = frame(&mut editor, &context, Vec::new());
    let text = visible_text(&output);
    assert!(text.iter().any(|value| value.contains("medications.toml")));
    assert!(
        !text
            .iter()
            .any(|value| value == "Scelta del file" || value == "File da modificare")
    );
    assert_eq!(
        editor.selected_document_path(),
        Some(medication_path.as_path())
    );
    output.drop_without_applying_deltas();
}

#[test]
fn patient_problem_file_is_selected_validated_and_applied_for_the_right_person() {
    let fixture = Fixture::new();
    let path = fixture.accounts_path();
    for name in ["source-b", "metadata-b", "build-b"] {
        fs::create_dir(fixture.0.join(name)).expect("cartella seconda persona sintetica");
    }
    let accounts_text = format!(
        "{}\n[[person]]\nid = 'synthetic-patient-b'\ndisplay_name = 'Patient B'\nsource_documents = '{}'\nmetadata_directory = '{}'\nlocal_build = '{}'\nusb_uuid = '1A2B-3C4D'\nenabled = true\n",
        fixture.accounts_text("Synthetic patient"),
        fixture.0.join("source-b").display(),
        fixture.0.join("metadata-b").display(),
        fixture.0.join("build-b").display()
    );
    fs::write(&path, &accounts_text).expect("profilo sintetico");
    let other_path = fixture.0.join("metadata/problems.toml");
    let metadata_path = fixture.0.join("metadata-b/problems.toml");
    let original = "[[problem]]\nid = 'synthetic-problem'\ntitle = 'Original'\n";
    fs::write(&metadata_path, original).expect("metadati sintetici");
    fs::write(&other_path, original).expect("metadati altra persona");
    let accounts = sanikey_core::config::validate_accounts_draft(&accounts_text, &path, None)
        .expect("profilo sintetico valido");
    let context = egui::Context::default();
    context.enable_accesskit();
    let mut editor = ConfigEditorState::open(&accounts, "synthetic-patient-b").expect("editor");
    assert!(editor.select_document_path(&metadata_path));
    click_text(&mut editor, &context, "TOML avanzato");
    let invalid = "[[problem]]\nid = 'synthetic-problem'\n";
    replace_text(
        &mut editor,
        &context,
        |node| {
            node.role() == accesskit::Role::TextInput
                && node
                    .value()
                    .is_some_and(|value| value.contains("synthetic-problem"))
        },
        invalid,
    );
    let invalid_frame = frame(&mut editor, &context, Vec::new());
    let displayed = visible_text(&invalid_frame);
    invalid_frame.drop_without_applying_deltas();
    assert!(
        displayed
            .iter()
            .any(|text| text.contains("validazione") || text.contains("title")),
        "{displayed:?}"
    );
    click_text(&mut editor, &context, "Applica");
    assert_eq!(
        fs::read_to_string(&metadata_path).expect("metadati attivi"),
        original
    );
    let corrected = "[[problem]]\nid = 'synthetic-problem'\ntitle = 'Updated'\n";
    replace_text(
        &mut editor,
        &context,
        |node| {
            node.role() == accesskit::Role::TextInput
                && node
                    .value()
                    .is_some_and(|value| value.contains("synthetic-problem"))
        },
        corrected,
    );
    click_text(&mut editor, &context, "Applica");
    assert_eq!(
        fs::read_to_string(&metadata_path).expect("metadati applicati"),
        corrected
    );
    assert_eq!(
        fs::read_to_string(&other_path).expect("metadati altra persona"),
        original
    );
    assert_eq!(editor.outcome(), ConfigEditorOutcome::ReloadRequired);
}

#[test]
fn configuration_selectors_open_the_disambiguated_file_and_lock_with_unsaved_draft() {
    let fixture = Fixture::new();
    let profile_path = fixture.accounts_path();
    for name in ["source-b", "metadata-b", "build-b"] {
        fs::create_dir(fixture.0.join(name)).expect("cartella seconda persona sintetica");
    }
    let accounts_text = format!(
        "{}\n[[person]]\nid = 'synthetic-patient-b'\ndisplay_name = 'Patient B'\nsource_documents = '{}'\nmetadata_directory = '{}'\nlocal_build = '{}'\nusb_uuid = '1A2B-3C4D'\nenabled = true\n",
        fixture.accounts_text("Synthetic patient"),
        fixture.0.join("source-b").display(),
        fixture.0.join("metadata-b").display(),
        fixture.0.join("build-b").display()
    );
    fs::write(&profile_path, accounts_text).expect("profilo sintetico");
    let patient_a_problem = fixture.0.join("metadata/problems.toml");
    let patient_b_problem = fixture.0.join("metadata-b/problems.toml");
    let original = "[[problem]]\nid = 'synthetic-problem'\ntitle = 'Original'\n";
    fs::write(&patient_a_problem, original).expect("problema sintetico persona A");
    fs::write(&patient_b_problem, original).expect("problema sintetico persona B");

    let mut app = DesktopApp::default();
    app.import_profile(&profile_path);
    let context = egui::Context::default();
    context.enable_accesskit();

    click_app_text(&mut app, &context, "Synthetic patient");
    click_app_text(&mut app, &context, "Tutti");
    assert!(app.config_editor_all_people);
    assert_eq!(
        app.config_editor_selected_file.as_deref(),
        Some(profile_path.as_path())
    );
    click_app_text(
        &mut app,
        &context,
        "accounts.toml · Account globali e override persona",
    );
    let all_people_menu = app_frame(&mut app, &context, Vec::new());
    let all_people_rows = visible_text(&all_people_menu);
    all_people_menu.drop_without_applying_deltas();
    assert!(
        all_people_rows
            .iter()
            .any(|text| text == "accounts.toml · Account globali e override persona")
    );
    assert!(
        !all_people_rows
            .iter()
            .any(|text| text.contains("problems.toml") || text.contains("therapies.toml"))
    );

    click_app_text(&mut app, &context, "Tutti");
    click_app_text(&mut app, &context, "Patient B");
    assert_eq!(
        app.config_editor_person.as_deref(),
        Some("synthetic-patient-b")
    );
    click_app_text(
        &mut app,
        &context,
        "accounts.toml · Account globali e override persona",
    );
    let patient_menu = app_frame(&mut app, &context, Vec::new());
    let patient_rows = visible_text(&patient_menu);
    assert!(
        patient_rows
            .iter()
            .any(|text| text == "therapies.toml · Terapie")
    );
    patient_menu.drop_without_applying_deltas();
    click_app_text(&mut app, &context, "therapies.toml · Terapie");
    assert_eq!(
        app.config_editor_selected_file.as_deref(),
        Some(fixture.0.join("metadata-b/therapies.toml").as_path())
    );
    click_app_text(&mut app, &context, "therapies.toml · Terapie");
    click_app_text(&mut app, &context, "problems.toml · Problemi");
    assert_eq!(
        app.config_editor_selected_file.as_deref(),
        Some(patient_b_problem.as_path())
    );
    click_app_text(&mut app, &context, "Apri file selezionato");
    assert!(app.show_config_editor);
    let opened = app
        .config_editor
        .as_ref()
        .expect("editor aperto per persona B");
    assert!(opened.document_infos().iter().any(|document| {
        document.path == patient_b_problem && document.label == "Metadati · Problemi"
    }));

    let editor = app.config_editor.as_mut().expect("editor configurazione");
    click_text(editor, &context, "TOML avanzato");
    replace_text(
        editor,
        &context,
        |node| {
            node.role() == accesskit::Role::TextInput
                && node
                    .value()
                    .is_some_and(|value| value.contains("synthetic-problem"))
        },
        "[[problem]]\nid = 'synthetic-problem'\ntitle = 'Unsaved draft'\n",
    );
    assert!(
        app.config_editor
            .as_ref()
            .is_some_and(ConfigEditorState::has_unsaved_drafts)
    );

    click_app_text(&mut app, &context, "Patient B");
    assert_eq!(
        app.config_editor_person.as_deref(),
        Some("synthetic-patient-b")
    );
    assert!(!app.config_editor_all_people);
    assert_eq!(
        app.config_editor_selected_file.as_deref(),
        Some(patient_b_problem.as_path()),
        "la bozza non salvata impedisce di cambiare persona o file"
    );
}

#[test]
fn all_people_opens_shared_dictionary_in_its_actual_person_context() {
    let fixture = Fixture::new();
    let profile_path = fixture.accounts_path();
    let shared_dictionary = fixture.0.join("shared/dictionary-shared.toml");
    fs::create_dir(fixture.0.join("shared")).expect("directory condivisa sintetica");
    fs::write(&shared_dictionary, "[terms]\nrx = ['radiografia']\n")
        .expect("dizionario condiviso sintetico");
    let mut accounts_text = fixture.accounts_text("Patient A");
    for suffix in ["b", "c"] {
        for prefix in ["source", "metadata", "build"] {
            fs::create_dir(fixture.0.join(format!("{prefix}-{suffix}")))
                .expect("cartella persona sintetica");
        }
        accounts_text.push_str(&format!(
            "\n[[person]]\nid = 'synthetic-patient-{suffix}'\ndisplay_name = 'Patient {suffix}'\nsource_documents = '{}'\nmetadata_directory = '{}'\nlocal_build = '{}'\nusb_uuid = '1A2B-3C4D'\nenabled = true\n[person.search]\ndictionary = '{}'\n",
            fixture.0.join(format!("source-{suffix}")).display(),
            fixture.0.join(format!("metadata-{suffix}")).display(),
            fixture.0.join(format!("build-{suffix}")).display(),
            shared_dictionary.display(),
        ));
    }
    fs::write(&profile_path, accounts_text).expect("profilo con tre persone sintetiche");

    let mut app = DesktopApp::default();
    app.import_profile(&profile_path);
    let context = egui::Context::default();
    context.enable_accesskit();
    app_frame(&mut app, &context, Vec::new()).drop_without_applying_deltas();
    assert_eq!(
        app.config_editor_person.as_deref(),
        Some("synthetic-patient")
    );
    click_app_text(&mut app, &context, "Patient A");
    click_app_text(&mut app, &context, "Tutti");
    assert!(app.config_editor_all_people);
    assert_eq!(
        app.config_editor_person.as_deref(),
        Some("synthetic-patient")
    );
    let shared_option = app
        .config_editor_options
        .as_ref()
        .expect("catalogo Tutti")
        .iter()
        .find(|document| document.path == shared_dictionary)
        .expect("file condiviso da b e c disponibile in Tutti");
    let shared_row = format!("dictionary-shared.toml · {}", shared_option.label);
    click_app_text(
        &mut app,
        &context,
        "accounts.toml · Account globali e override persona",
    );
    click_app_text(&mut app, &context, &shared_row);
    click_app_text(&mut app, &context, "Apri file selezionato");

    assert!(app.show_config_editor);
    assert!(app.config_editor_all_people);
    assert_eq!(
        app.config_editor_person.as_deref(),
        Some("synthetic-patient-b")
    );
    assert_eq!(
        app.config_editor_selected_file.as_deref(),
        Some(shared_dictionary.as_path())
    );
    click_app_text(&mut app, &context, "Tutti");
    assert!(app.config_editor_all_people);
    assert_eq!(
        app.config_editor_person.as_deref(),
        Some("synthetic-patient-b")
    );
    assert_eq!(
        app.config_editor_selected_file.as_deref(),
        Some(shared_dictionary.as_path())
    );
    let editor = app.config_editor.as_mut().expect("editor condiviso aperto");
    let output = frame(editor, &context, Vec::new());
    let visible = visible_text(&output);
    output.drop_without_applying_deltas();
    assert!(
        visible
            .iter()
            .any(|text| { text == &format!("Percorso: {}", shared_dictionary.display()) }),
        "l'editor deve mostrare il file condiviso selezionato: {visible:?}"
    );

    let editor = app.config_editor.as_mut().expect("editor condiviso aperto");
    assert!(editor.select_document_path(&profile_path));
    app_frame(&mut app, &context, Vec::new()).drop_without_applying_deltas();
    assert_eq!(
        app.config_editor_selected_file.as_deref(),
        Some(profile_path.as_path())
    );
    app_frame(&mut app, &context, Vec::new()).drop_without_applying_deltas();
    assert_eq!(
        app.config_editor_selected_file.as_deref(),
        Some(profile_path.as_path())
    );

    let person_file = fixture.0.join("metadata-b/problems.toml");
    assert!(
        app.config_editor
            .as_mut()
            .unwrap()
            .select_document_path(&person_file)
    );
    app_frame(&mut app, &context, Vec::new()).drop_without_applying_deltas();
    assert!(!app.config_editor_all_people);
    assert_eq!(
        app.config_editor_person.as_deref(),
        Some("synthetic-patient-b")
    );
    assert_eq!(
        app.config_editor_selected_file.as_deref(),
        Some(person_file.as_path())
    );
    app_frame(&mut app, &context, Vec::new()).drop_without_applying_deltas();
    assert_eq!(
        app.config_editor_selected_file.as_deref(),
        Some(person_file.as_path())
    );
}

#[test]
fn patient_search_dictionary_alias_draft_blocks_invalid_values_and_applies_corrections() {
    let fixture = Fixture::new();
    let accounts_path = fixture.accounts_path();
    let patient_b_source = fixture.0.join("source-b");
    let patient_b_metadata = fixture.0.join("metadata-b");
    let patient_b_build = fixture.0.join("build-b");
    for path in [&patient_b_source, &patient_b_metadata, &patient_b_build] {
        fs::create_dir(path).expect("directory sintetica per la seconda persona");
    }

    let patient_a_dictionary = fixture.0.join("dictionary-a.toml");
    let patient_b_dictionary = fixture.0.join("dictionary-b.toml");
    let patient_a_original = "[terms]\nrx = [\"radiografia\"]\n";
    let patient_b_original = "[terms]\nct = [\"tomografia\"]\n";
    fs::write(&patient_a_dictionary, patient_a_original).expect("dizionario sintetico A");
    fs::write(&patient_b_dictionary, patient_b_original).expect("dizionario sintetico B");

    let account_template = fixture.accounts_text("Patient A");
    let (account_header, patient_a_body) = account_template
        .split_once("[[person]]")
        .expect("account fixture contiene una persona");
    let accounts_text = format!(
        "{account_header}[global.search]\ndictionary = '{}'\n[[person]]\n{}\n[[person]]\nid = 'synthetic-patient-b'\ndisplay_name = 'Patient B'\nsource_documents = '{}'\nmetadata_directory = '{}'\nlocal_build = '{}'\nusb_uuid = '1A2B-3C4D'\nenabled = true\n[person.search]\ndictionary = '{}'\n",
        patient_a_dictionary.display(),
        patient_a_body,
        patient_b_source.display(),
        patient_b_metadata.display(),
        patient_b_build.display(),
        patient_b_dictionary.display(),
    );
    fs::write(&accounts_path, &accounts_text).expect("account sintetici");
    let accounts =
        sanikey_core::config::validate_accounts_draft(&accounts_text, &accounts_path, None)
            .expect("account sintetici validi");

    let context = egui::Context::default();
    context.enable_accesskit();
    let mut editor =
        ConfigEditorState::open(&accounts, "synthetic-patient-b").expect("editor persona B");
    assert!(editor.select_document_path(&patient_b_dictionary));
    click_text(&mut editor, &context, "TOML avanzato");

    let invalid = "[terms]\nct = []\n";
    replace_text(
        &mut editor,
        &context,
        |node| {
            node.role() == accesskit::Role::TextInput
                && node
                    .value()
                    .is_some_and(|value| value.contains("tomografia"))
        },
        invalid,
    );
    let invalid_frame = frame(&mut editor, &context, Vec::new());
    let displayed = visible_text(&invalid_frame);
    invalid_frame.drop_without_applying_deltas();
    assert!(
        displayed
            .iter()
            .any(|text| text.contains("lista non vuota")),
        "errore di validazione alias visibile: {displayed:?}"
    );
    click_text(&mut editor, &context, "Applica");
    assert_eq!(editor.outcome(), ConfigEditorOutcome::Unchanged);
    assert_eq!(
        fs::read_to_string(&patient_b_dictionary).expect("dizionario B invariato"),
        patient_b_original
    );
    assert_eq!(
        fs::read_to_string(&patient_a_dictionary).expect("dizionario A invariato"),
        patient_a_original
    );

    let corrected = "[terms]\nct = [\"tomografia computerizzata\"]\n";
    replace_text(
        &mut editor,
        &context,
        |node| {
            node.role() == accesskit::Role::TextInput
                && node.value().is_some_and(|value| value.contains("ct = []"))
        },
        corrected,
    );
    click_text(&mut editor, &context, "Applica");

    assert_eq!(editor.outcome(), ConfigEditorOutcome::ReloadRequired);
    assert_eq!(
        fs::read_to_string(&patient_b_dictionary).expect("dizionario B applicato"),
        corrected
    );
    assert_eq!(
        fs::read_to_string(&patient_a_dictionary).expect("dizionario A non modificato"),
        patient_a_original
    );
}

#[test]
fn file_picker_creation_and_explicit_deletion_use_the_selected_synthetic_person() {
    let fixture = Fixture::new();
    let accounts_path = fixture.accounts_path();
    let global_dictionary = fixture.0.join("global-dictionary.toml");
    fs::write(&global_dictionary, "[terms]\nrx = ['radiografia']\n").expect("dizionario globale");
    let basic_accounts = fixture.accounts_text("Synthetic patient");
    let (accounts_header, accounts_person) = basic_accounts
        .split_once("[[person]]")
        .expect("persona sintetica");
    let accounts_text = format!(
        "{accounts_header}[[person]]{}\n[person.search]\ndictionary = '{}'\n",
        accounts_person,
        global_dictionary.display(),
    );
    fs::write(&accounts_path, &accounts_text).expect("profilo sintetico");
    let accounts =
        sanikey_core::config::validate_accounts_draft(&accounts_text, &accounts_path, None)
            .expect("profilo valido");
    let parameters = fixture.0.join("metadata/parameters.toml");
    let context = egui::Context::default();
    context.enable_accesskit();
    let mut editor =
        ConfigEditorState::open(&accounts, "synthetic-patient").expect("editor sintetico");

    replace_text_below(
        &mut editor,
        &context,
        "Nuovo dizionario nella cartella metadata",
        "dizionario-sintetico.toml",
    );
    let entered = frame(&mut editor, &context, Vec::new());
    assert!(
        visible_text(&entered)
            .iter()
            .any(|text| text.contains("dizionario-sintetico.toml")),
        "filename shown after entry: {:?}",
        visible_text(&entered)
    );
    entered.drop_without_applying_deltas();
    click_text(&mut editor, &context, "Crea dizionario vuoto");
    let dictionary = fixture.0.join("metadata/dizionario-sintetico.toml");
    let created_frame = frame(&mut editor, &context, Vec::new());
    let created_text = visible_text(&created_frame);
    created_frame.drop_without_applying_deltas();
    assert!(
        created_text
            .iter()
            .any(|text| text.contains("Dizionario creato")),
        "creation response: {created_text:?}"
    );
    assert_eq!(
        fs::read_to_string(&dictionary).expect("dizionario creato"),
        ""
    );

    assert!(editor.select_document_path(&global_dictionary));
    click_text(&mut editor, &context, "Elimina file selezionato…");
    frame(&mut editor, &context, Vec::new()).drop_without_applying_deltas();
    click_text(&mut editor, &context, "Elimina il file selezionato");
    assert!(
        !global_dictionary.exists(),
        "la cancellazione confermata supporta anche il dizionario globale attivo"
    );

    assert!(editor.select_document_path(&parameters));
    let picker_frame = frame(&mut editor, &context, Vec::new());
    assert!(
        visible_text(&picker_frame)
            .iter()
            .any(|text| text.contains("parameters.toml")),
        "selected config file: {:?}",
        visible_text(&picker_frame)
    );
    picker_frame.drop_without_applying_deltas();
    click_text(&mut editor, &context, "Crea file vuoto selezionato");
    assert_eq!(
        fs::read_to_string(&parameters).expect("file di regole creato"),
        ""
    );
    let selected = frame(&mut editor, &context, Vec::new());
    assert!(
        visible_text(&selected)
            .iter()
            .any(|text| text.contains("parameters.toml"))
    );
    selected.drop_without_applying_deltas();

    click_text(&mut editor, &context, "Elimina file selezionato…");
    frame(&mut editor, &context, Vec::new()).drop_without_applying_deltas();
    click_text(&mut editor, &context, "Elimina il file selezionato");
    assert!(
        !parameters.exists(),
        "la cancellazione confermata rimuove il file selezionato"
    );
    assert!(dictionary.exists(), "la cancellazione non tocca altri file");
}

#[test]
fn guided_typed_integer_addition_can_be_applied_across_frames() {
    let fixture = Fixture::new();
    let path = fixture.accounts_path();
    fs::write(&path, fixture.accounts_text("Synthetic patient")).expect("profilo sintetico");

    let context = egui::Context::default();
    context.style_mut_of(egui::Theme::Light, |style| style.animation_time = 0.0);
    context.style_mut_of(egui::Theme::Dark, |style| style.animation_time = 0.0);
    context.enable_accesskit();
    let mut editor = ConfigEditorState::open_accounts_path(&path).expect("editor account");

    click_text(&mut editor, &context, "Sezione global");
    for _ in 0..3 {
        frame(&mut editor, &context, Vec::new()).drop_without_applying_deltas();
    }
    replace_placeholder_below(
        &mut editor,
        &context,
        "Sezione global",
        "nome",
        "repository_version",
    );
    click_accesskit_node_below(&mut editor, &context, "Sezione global", |node| {
        node.role() == accesskit::Role::ComboBox && node.value() == Some("Testo")
    });
    click_text(&mut editor, &context, "Intero");
    replace_placeholder_below(&mut editor, &context, "Sezione global", "Intero", "1");
    click_text_below(&mut editor, &context, "Aggiungi voce", "Sezione global");
    let validation = frame(&mut editor, &context, Vec::new());
    let rendered = visible_text(&validation);
    validation.drop_without_applying_deltas();
    assert!(
        rendered
            .iter()
            .any(|text| text.contains("Sintassi e validazione semantica valide.")),
        "validazione dopo l'aggiunta guidata: {rendered:?}"
    );
    click_text(&mut editor, &context, "Applica");

    let updated = fs::read_to_string(&path).expect("account aggiornato");
    assert!(updated.contains("repository_version = 1"), "{updated}");
    assert_eq!(editor.outcome(), ConfigEditorOutcome::ReloadRequired);
}

#[test]
fn guided_addition_to_dotted_table_stays_in_scope_and_preserves_other_bytes() {
    let fixture = Fixture::new();
    let path = fixture.accounts_path();
    let original = fixture.accounts_text("Synthetic patient").replace(
        "config_version = 1\n",
        "config_version = 1\nui.accent_color = \"#2563eb\"\n",
    );
    let parsed_original = toml_edit::Document::parse(original.clone()).expect("TOML dotted valido");
    assert!(
        parsed_original
            .as_table()
            .get("global")
            .and_then(toml_edit::Item::as_table)
            .and_then(|global| global.get("ui"))
            .and_then(toml_edit::Item::as_table)
            .is_some()
    );
    fs::write(&path, &original).expect("profilo sintetico con chiave dotted");

    let context = egui::Context::default();
    context.style_mut_of(egui::Theme::Light, |style| style.animation_time = 0.0);
    context.style_mut_of(egui::Theme::Dark, |style| style.animation_time = 0.0);
    context.enable_accesskit();
    let mut editor = ConfigEditorState::open_accounts_path(&path).expect("editor account");

    click_text(&mut editor, &context, "Sezione global");
    for _ in 0..3 {
        frame(&mut editor, &context, Vec::new()).drop_without_applying_deltas();
    }
    let expanded = frame(&mut editor, &context, Vec::new());
    let expanded_text = visible_text(&expanded);
    expanded.drop_without_applying_deltas();
    assert!(
        expanded_text.iter().any(|text| text == "ui")
            && expanded_text.iter().any(|text| text == "Sezione global.ui"),
        "tabella dotted non mostrata dopo espansione: {expanded_text:?}"
    );
    click_text(&mut editor, &context, "Sezione global.ui");
    for _ in 0..3 {
        frame(&mut editor, &context, Vec::new()).drop_without_applying_deltas();
    }
    replace_placeholder_below(
        &mut editor,
        &context,
        "Sezione global.ui",
        "nome",
        "subtitle",
    );
    replace_placeholder_below(
        &mut editor,
        &context,
        "Sezione global.ui",
        "Testo",
        "Testo sintetico",
    );
    click_text_below(&mut editor, &context, "Aggiungi voce", "Sezione global.ui");
    let addition = frame(&mut editor, &context, Vec::new());
    let after_add = visible_text(&addition);
    addition.drop_without_applying_deltas();
    assert!(
        after_add.iter().any(|text| text == "subtitle"),
        "aggiunta dotted rifiutata o non registrata: {after_add:?}"
    );
    assert!(
        after_add
            .iter()
            .any(|text| text.contains("Sintassi e validazione semantica valide.")),
        "validazione dopo l'aggiunta dotted: {after_add:?}"
    );
    click_text(&mut editor, &context, "Applica");

    let updated = fs::read_to_string(&path).expect("account aggiornato");
    let inserted = "ui.subtitle = \"Testo sintetico\"\n";
    assert!(
        updated.contains(inserted),
        "chiave dotted fuori contesto: {updated}; UI dopo Add: {after_add:?}; esito: {:?}",
        editor.outcome()
    );
    assert_eq!(updated.replacen(inserted, "", 1), original);

    let parsed = toml_edit::Document::parse(updated).expect("TOML aggiornato");
    let subtitle = parsed
        .as_table()
        .get("global")
        .and_then(toml_edit::Item::as_table)
        .and_then(|global| global.get("ui"))
        .and_then(toml_edit::Item::as_table)
        .and_then(|ui| ui.get("subtitle"))
        .and_then(toml_edit::Item::as_value)
        .and_then(toml_edit::Value::as_str);
    assert_eq!(subtitle, Some("Testo sintetico"));
    assert_eq!(editor.outcome(), ConfigEditorOutcome::ReloadRequired);
}
