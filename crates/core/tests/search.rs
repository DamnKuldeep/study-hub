use std::fs;
use studyhub_core::library::playlists::{NewPlaylist, NewVideo};
use studyhub_core::library::search::Filter;
use studyhub_core::Hub;
use tempfile::TempDir;

fn hub() -> (TempDir, Hub) {
    let dir = TempDir::new().unwrap();
    let hub = Hub::open(&dir.path().join("hub")).unwrap();
    (dir, hub)
}

fn import(dir: &TempDir, hub: &Hub, name: &str, body: &[u8]) -> String {
    let p = dir.path().join(name);
    fs::write(&p, body).unwrap();
    hub.import_file(None, &p).unwrap().id
}

fn kinds(hub: &Hub, q: &str) -> Vec<String> {
    hub.search(q, 20, &Filter::default()).unwrap().into_iter().map(|h| h.kind).collect()
}

#[test]
fn finds_titles_notes_marks_and_canvases_and_follows_edits() {
    let (d, hub) = hub();
    let pdf = import(&d, &hub, "Thermodynamics.pdf", b"%PDF-1.4");
    assert_eq!(kinds(&hub, "thermo"), vec!["item"]); // prefix of the last word

    let note = hub.add_note(&pdf, Some("p:7"), "entropy always increases").unwrap();
    let hits = hub.search("entropy", 10, &Filter::default()).unwrap();
    assert_eq!((hits[0].kind.as_str(), hits[0].anchor.as_deref(), hits[0].item_title.as_str()), ("note", Some("p:7"), "Thermodynamics"));
    // Stemming: "increase" finds "increases".
    assert_eq!(kinds(&hub, "increase"), vec!["note"]);

    hub.update_note(&note.id, "enthalpy instead").unwrap();
    assert!(hub.search("entropy", 10, &Filter::default()).unwrap().is_empty());
    assert_eq!(kinds(&hub, "enthalpy"), vec!["note"]);

    let mark = hub.add_annotation(&pdf, 3, "highlight", "#ffd54a", r#"{"rects":[],"text":"the second law"}"#).unwrap();
    assert_eq!(hub.search("second law", 10, &Filter::default()).unwrap()[0].anchor.as_deref(), Some("p:3"));
    hub.set_annotation_comment(&mark.id, "remember this").unwrap();
    assert_eq!(kinds(&hub, "remember"), vec!["mark"]);
    // Marks with no words (a pen stroke) aren't indexed.
    hub.add_annotation(&pdf, 3, "ink", "#e53935", r#"{"points":[],"width":0.005}"#).unwrap();

    let c = hub.create_canvas(&pdf, None, "Carnot cycle sketch").unwrap();
    assert_eq!(kinds(&hub, "carnot"), vec!["canvas"]);
    hub.rename_canvas(&c.id, "Heat engines").unwrap();
    assert!(hub.search("carnot", 10, &Filter::default()).unwrap().is_empty());

    hub.rename_item(&pdf, "Physics book").unwrap();
    assert!(hub.search("thermodynamics", 10, &Filter::default()).unwrap().is_empty());
    assert_eq!(kinds(&hub, "physics"), vec!["item"]);

    hub.delete_note(&note.id).unwrap();
    assert!(hub.search("enthalpy", 10, &Filter::default()).unwrap().is_empty());
}

#[test]
fn trashed_things_are_not_found_and_come_back_on_restore() {
    let (d, hub) = hub();
    let id = import(&d, &hub, "notes.txt", b"photosynthesis converts light");
    assert!(!hub.search("photosynthesis", 10, &Filter::default()).unwrap().is_empty());
    hub.trash_item(&id).unwrap();
    assert!(hub.search("photosynthesis", 10, &Filter::default()).unwrap().is_empty());
    hub.restore(&id).unwrap();
    assert!(!hub.search("photosynthesis", 10, &Filter::default()).unwrap().is_empty());
    hub.trash_item(&id).unwrap();
    hub.empty_trash().unwrap();
    assert!(hub.search("photosynthesis", 10, &Filter::default()).unwrap().is_empty());
}

#[test]
fn document_text_is_indexed_by_page_and_marked_done() {
    let (d, hub) = hub();
    let id = import(&d, &hub, "paper.pdf", b"%PDF-1.4");
    assert_eq!(hub.unindexed_pdfs().unwrap().len(), 1);
    hub.index_pages(&id, &[(1, "intro to   graphs".into()), (2, String::new()), (9, "spanning trees".into())]).unwrap();
    assert!(hub.is_indexed(&id).unwrap());
    assert!(hub.unindexed_pdfs().unwrap().is_empty());
    let h = &hub.search("spanning", 10, &Filter::default()).unwrap()[0];
    assert_eq!((h.kind.as_str(), h.anchor.as_deref()), ("doc", Some("p:9")));
    // The marker row never shows up as a hit, and re-indexing replaces the old text.
    hub.index_pages(&id, &[(1, "only this".into())]).unwrap();
    assert!(hub.search("spanning", 10, &Filter::default()).unwrap().is_empty());
    // A scan with no text is still "done".
    let scan = import(&d, &hub, "scan.pdf", b"%PDF-1.4 scan");
    hub.index_pages(&scan, &[]).unwrap();
    assert!(hub.unindexed_pdfs().unwrap().is_empty());
}

#[test]
fn text_files_are_indexed_on_import_with_line_positions() {
    let (d, hub) = hub();
    let mut body = String::new();
    for i in 1..=100 {
        body.push_str(&format!("line {i}\n"));
    }
    body.push_str("needle in the last block\n");
    let id = import(&d, &hub, "big.py", body.as_bytes());
    let h = &hub.search("needle", 10, &Filter::default()).unwrap()[0];
    assert_eq!((h.item_id.as_str(), h.anchor.as_deref()), (id.as_str(), Some("l:81")));
}

#[test]
fn odd_input_is_harmless_and_long_documents_dont_crowd_results() {
    let (d, hub) = hub();
    assert!(hub.search("", 10, &Filter::default()).unwrap().is_empty());
    assert!(hub.search("  \"*()  ", 10, &Filter::default()).unwrap().is_empty());
    assert!(hub.search("AND OR NOT NEAR", 10, &Filter::default()).is_ok());
    let id = import(&d, &hub, "long.pdf", b"%PDF-1.4");
    let pages: Vec<_> = (1..=30).map(|p| (p, format!("matrix page {p}"))).collect();
    hub.index_pages(&id, &pages).unwrap();
    let other = import(&d, &hub, "other.txt", b"matrix algebra");
    let hits = hub.search("matrix", 10, &Filter::default()).unwrap();
    assert_eq!(hits.iter().filter(|h| h.item_id == id).count(), 3);
    assert!(hits.iter().any(|h| h.item_id == other));
    // Playlists and videos are searchable by title too.
    let pl = NewPlaylist { external_id: "P".into(), title: "Lectures".into(), url: "u".into(), videos: vec![NewVideo { external_id: "a".into(), title: "Eigenvalues explained".into(), duration: 60 }] };
    hub.add_playlist(None, &pl).unwrap();
    assert_eq!(hub.search("eigenvalues", 10, &Filter::default()).unwrap()[0].item_kind, "video");
}

#[test]
fn searches_can_be_limited_by_type_folder_tag_and_place() {
    let (d, hub) = hub();
    let physics = hub.create_folder(None, "Physics", None).unwrap();
    let optics = hub.create_folder(Some(&physics.id), "Optics", None).unwrap();
    let maths = hub.create_folder(None, "Maths", None).unwrap();
    let wave_pdf = {
        let p = d.path().join("waves.pdf");
        fs::write(&p, b"%PDF-1").unwrap();
        hub.import_file(Some(&optics.id), &p).unwrap().id
    };
    let wave_txt = {
        let p = d.path().join("waves.txt");
        fs::write(&p, b"waves in water").unwrap();
        hub.import_file(Some(&maths.id), &p).unwrap().id
    };
    let loose = {
        let p = d.path().join("loose waves.txt");
        fs::write(&p, b"nothing").unwrap();
        hub.import_file(None, &p).unwrap().id
    };
    hub.add_note(&wave_pdf, Some("p:2"), "diffraction of waves").unwrap();
    hub.add_tag(&wave_txt, "exam").unwrap();

    let ids = |f: Filter| -> Vec<String> {
        let mut v: Vec<String> = hub.search("waves", 20, &f).unwrap().into_iter().map(|h| h.item_id).collect();
        v.sort();
        v.dedup();
        v
    };
    let sorted = |mut v: Vec<String>| { v.sort(); v };
    assert_eq!(ids(Filter::default()).len(), 3);
    assert_eq!(ids(Filter { item_kinds: vec!["pdf".into()], ..Default::default() }), vec![wave_pdf.clone()]);
    assert_eq!(ids(Filter { item_kinds: vec!["text".into()], ..Default::default() }), sorted(vec![wave_txt.clone(), loose.clone()]));
    // A folder includes its subfolders; "unsorted" is the loose files.
    assert_eq!(ids(Filter { folder: Some(physics.id.clone()), ..Default::default() }), vec![wave_pdf.clone()]);
    assert_eq!(ids(Filter { folder: Some(maths.id.clone()), ..Default::default() }), vec![wave_txt.clone()]);
    assert_eq!(ids(Filter { folder: Some("unsorted".into()), ..Default::default() }), vec![loose.clone()]);
    assert_eq!(ids(Filter { tag: Some("#Exam".into()), ..Default::default() }), vec![wave_txt.clone()]);
    // Places: only notes, only titles, only text inside files.
    let only = |part: &str| hub.search("waves", 20, &Filter { parts: vec![part.into()], ..Default::default() }).unwrap();
    assert!(only("note").iter().all(|h| h.kind == "note") && only("note").len() == 1);
    assert!(only("item").iter().all(|h| h.kind == "item") && only("item").len() == 3);
    assert!(only("doc").iter().all(|h| h.kind == "doc") && only("doc").len() == 1);
    // Filters combine.
    assert!(ids(Filter { item_kinds: vec!["pdf".into()], folder: Some(maths.id.clone()), ..Default::default() }).is_empty());
}

#[test]
fn scanned_pages_are_known_and_become_searchable_once_read() {
    let (d, hub) = hub();
    let id = import(&d, &hub, "scan.pdf", b"%PDF-1.4 scanned");
    hub.index_pages(&id, &[(1, "typed introduction about heat".into()), (2, String::new()), (3, String::new())]).unwrap();
    let info = hub.scan_info(&id).unwrap();
    assert_eq!((info.total, info.blank.clone()), (3, vec![2, 3]));
    hub.save_ocr(&id, 2, "the   Carnot cycle has four steps").unwrap();
    assert_eq!(hub.scan_info(&id).unwrap().blank, vec![3], "page 2 is no longer blank");
    let h = &hub.search("carnot", 10, &Filter::default()).unwrap()[0];
    assert_eq!(h.anchor.as_deref(), Some("p:2"));
    assert!(!hub.search("heat", 10, &Filter::default()).unwrap().is_empty(), "the typed page is still there");
    // indexing the document again keeps what was read from the picture
    hub.index_pages(&id, &[(1, "typed introduction about heat".into()), (2, String::new()), (3, String::new())]).unwrap();
    assert_eq!(hub.scan_info(&id).unwrap().blank, vec![3]);
    assert!(!hub.search("carnot", 10, &Filter::default()).unwrap().is_empty());
    assert!(hub.save_ocr(&id, 0, "x").is_err() && hub.save_ocr(&id, 3, "  ").is_err());
}
