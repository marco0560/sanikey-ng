//! Regressioni sintetiche per caricamento, ricerca e presentazione della revisione AIFA.

use super::{
    AifaCandidate, AifaCandidateSearch, DesktopApp, TestDirectory, click_text, load_aifa_people,
    profile_with_document,
};
use eframe::egui;
use sanikey_core::{
    metadata::load_curated_metadata_with_current_imports, observation_imports::import_observations,
};

#[test]
fn aifa_review_ui_survives_conflicting_observation_metadata() {
    let directory = TestDirectory::new();
    let profile = profile_with_document(&directory);
    let person = profile
        .accounts()
        .people
        .first()
        .expect("persona sintetica");
    std::fs::write(
        person.metadata_directory.join("medications.toml"),
        "[[medication]]\nid='drug-a'\nname='Farmaco sintetico'\nactive_ingredient='principio'\nform='compresse'\nstrength_per_unit='10 mg'\n",
    )
    .expect("farmaco sintetico");
    std::fs::write(
        person.source_documents.join("input.csv"),
        "Data,Peso\n2026-01-02,70.5\n",
    )
    .expect("sorgente CSV sintetica");
    std::fs::write(
        person.metadata_directory.join("observation_imports.toml"),
        "[[series]]\nid='peso'\nname='Peso importato'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n",
    )
    .expect("manifest osservazioni sintetico");
    let observations = person.metadata_directory.join("observations");
    std::fs::create_dir_all(&observations).expect("directory osservazioni sintetica");
    std::fs::write(
        observations.join("series.toml"),
        "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n",
    )
    .expect("serie curata sintetica");
    import_observations(&person.metadata_directory, &person.source_documents)
        .expect("importazione osservazioni sintetica");
    let imported_points = std::fs::read_to_string(observations.join("imported/points.toml"))
        .expect("punti importati sintetici");
    assert!(imported_points.contains("numeric_value = 70.5"));
    let curated_points = imported_points.replace("numeric_value = 70.5", "numeric_value = 71.5");
    assert_ne!(curated_points, imported_points, "valore curato divergente");
    std::fs::write(observations.join("curated_points.toml"), curated_points)
        .expect("punto curato in conflitto sintetico");
    let conflict = load_curated_metadata_with_current_imports(
        &person.metadata_directory,
        &person.source_documents,
    )
    .expect_err("loader completo rifiuta il conflitto curato/importato");
    assert!(
        conflict
            .message()
            .contains("in conflitto con l'importazione")
    );

    let mut people = load_aifa_people(std::slice::from_ref(person))
        .expect("revisione AIFA indipendente dai metadati osservazioni");
    assert_eq!(people[0].medications.len(), 1);
    let medication = &mut people[0].medications[0];
    medication.search = Some(AifaCandidateSearch {
        exact: vec![AifaCandidate {
            title: "Farmaco sintetico 10 mg".into(),
            codice_sis: "123".into(),
            aic6: "456".into(),
            active_ingredients: vec!["principio".into()],
            form: Some("compresse".into()),
            strength: Some("10 mg".into()),
            company: Some("Azienda sintetica".into()),
            atc: Vec::new(),
            routes: Vec::new(),
            packages: Vec::new(),
            mismatches: Vec::new(),
        }],
        ..AifaCandidateSearch::default()
    });
    medication.status = "Ricerca sintetica pronta.".into();

    let mut app = DesktopApp {
        aifa_people: Some(people),
        ..DesktopApp::default()
    };
    app.settings.language = super::super::settings::Language::Italian;
    let context = egui::Context::default();
    context.enable_accesskit();
    context.data_mut(|data| {
        data.insert_temp(
            egui::Id::unique(super::super::DESKTOP_TAB_ID),
            super::super::DesktopTab::Aifa,
        );
    });
    assert_eq!(
        context.data(|data| {
            data.get_temp::<super::super::DesktopTab>(egui::Id::unique(
                super::super::DESKTOP_TAB_ID,
            ))
        }),
        Some(super::super::DesktopTab::Aifa)
    );
    let mut frame = eframe::Frame::_new_kittest();
    let output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1000.0, 3000.0),
            )),
            ..Default::default()
        },
        |ui| eframe::App::ui(&mut app, ui, &mut frame),
    );
    let tree = output
        .platform_output
        .accesskit_update
        .as_ref()
        .expect("albero AccessKit AIFA");
    let labels = tree
        .nodes
        .iter()
        .flat_map(|(_, node)| [node.label(), node.value()])
        .flatten()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    assert_eq!(
        context.data(|data| {
            data.get_temp::<super::super::DesktopTab>(egui::Id::unique(
                super::super::DESKTOP_TAB_ID,
            ))
        }),
        Some(super::super::DesktopTab::Aifa),
        "la GUI deve conservare il tab AIFA"
    );
    let manual_search_is_labelled = tree.nodes.iter().any(|(_, node)| {
        node.role() == egui::accesskit::Role::TextInput
            && node.labelled_by().iter().any(|label_id| {
                tree.nodes
                    .iter()
                    .find(|(node_id, _)| node_id == label_id)
                    .and_then(|(_, label)| label.value())
                    == Some("Ricerca manuale")
            })
    });

    output.drop_without_applying_deltas();
    assert!(
        labels
            .iter()
            .any(|label| label == "Cerca nome e principio attivo")
    );
    assert!(labels.iter().any(|label| label == "Cerca testo"));
    assert!(manual_search_is_labelled);
    assert!(labels.iter().any(|label| label == "Candidati esatti"));
    assert!(
        labels
            .iter()
            .any(|label| label == "Farmaco sintetico 10 mg · 10 mg · compresse")
    );
    assert_eq!(
        app.aifa_people.as_ref().unwrap()[0].medications[0]
            .medication
            .name,
        "Farmaco sintetico"
    );
    assert!(
        app.aifa_people.as_ref().unwrap()[0].medications[0]
            .search
            .as_ref()
            .is_some_and(|search| search.exact.len() == 1),
        "il risultato AIFA sintetico è mostrato senza interrogare il servizio"
    );
    click_text(
        &mut app,
        &context,
        &mut frame,
        "Farmaco sintetico 10 mg · 10 mg · compresse",
    );
    assert_eq!(
        app.aifa_people.as_ref().unwrap()[0].medications[0].selected_candidate,
        Some(0),
        "il candidato da confermare resta selezionabile dalla GUI"
    );
    let output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1000.0, 3000.0),
            )),
            ..Default::default()
        },
        |ui| eframe::App::ui(&mut app, ui, &mut frame),
    );
    let tree = output
        .platform_output
        .accesskit_update
        .as_ref()
        .expect("albero AccessKit dopo la selezione del candidato");
    let labels = tree
        .nodes
        .iter()
        .flat_map(|(_, node)| [node.label(), node.value()])
        .flatten()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    output.drop_without_applying_deltas();
    assert!(
        labels
            .iter()
            .any(|label| label == "Conferma candidato e verifica FI/RCP")
    );
}
