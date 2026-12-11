use studyhub_core::backup;
use studyhub_core::library::playlists::{NewPlaylist, NewVideo};
use studyhub_core::Hub;
use tempfile::TempDir;

fn filled(dir: &std::path::Path) -> Hub {
    let hub = Hub::open(dir).unwrap();
    let folder = hub.create_folder(None, "Biology", None).unwrap();
    let src = dir.join("notes.txt");
    std::fs::write(&src, "mitochondria are the powerhouse").unwrap();
    let file = hub.import_file(Some(&folder.id), &src).unwrap();
    hub.add_note(&file.id, None, "remember this").unwrap();
    hub.add_annotation(&file.id, 1, "highlight", "#ffd54a", "{}").unwrap();
    let page = hub.create_page(Some(&folder.id), "Cell notes", "# Cells\n\nA body.").unwrap();
    hub.add_playlist(Some(&folder.id), &NewPlaylist {
        external_id: "PL1".into(),
        title: "Lectures".into(),
        url: "https://www.youtube.com/playlist?list=PL1".into(),
        videos: vec![NewVideo { external_id: "v1".into(), title: "One".into(), duration: 60 }],
    }).unwrap();
    hub.set_setting("display_name", "Asha").unwrap();
    assert!(!page.id.is_empty());
    hub
}

#[test]
fn a_backup_brings_everything_back_on_a_new_computer() {
    let old = TempDir::new().unwrap();
    let hub = filled(&old.path().join("hub"));
    let zip = old.path().join("backup.zip");
    let made = hub.write_backup(&zip).unwrap();
    assert!(made.items >= 3 && made.files >= 1);
    assert_eq!(backup::inspect(&zip).unwrap().items, made.items);
    drop(hub);

    let new = TempDir::new().unwrap();
    let dir = new.path().join("StudyHub");
    assert!(backup::restore(&zip, &dir).unwrap().is_none(), "nothing was there to move aside");
    let back = Hub::open(&dir).unwrap();
    assert_eq!(back.folders().unwrap().len(), 1);
    let folder = back.folders().unwrap()[0].folder.id.clone();
    let items = back.items_in(Some(&folder)).unwrap();
    assert_eq!(items.len(), 3, "file, page and playlist");
    let file = items.iter().find(|i| i.title.starts_with("notes")).unwrap();
    assert_eq!(std::fs::read_to_string(back.file_path(file).unwrap()).unwrap(), "mitochondria are the powerhouse");
    let page = items.iter().find(|i| i.title == "Cell notes").unwrap();
    assert!(back.read_page(&page.id).unwrap().contains("A body."));
    assert_eq!(back.setting("display_name").unwrap().as_deref(), Some("Asha"));
    assert_eq!(back.notes(&file.id).unwrap().len(), 1);
    assert_eq!(back.annotations(&file.id).unwrap().len(), 1);
}

#[test]
fn restoring_over_existing_data_keeps_the_old_data_aside() {
    let a = TempDir::new().unwrap();
    let hub = filled(&a.path().join("hub"));
    let zip = a.path().join("b.zip");
    hub.write_backup(&zip).unwrap();
    drop(hub);

    let b = TempDir::new().unwrap();
    let dir = b.path().join("hub");
    let other = Hub::open(&dir).unwrap();
    other.create_folder(None, "Chemistry", None).unwrap();
    drop(other);

    let aside = backup::restore(&zip, &dir).unwrap().expect("old data moved aside");
    assert!(aside.join("library.db").is_file());
    let back = Hub::open(&dir).unwrap();
    assert_eq!(back.folders().unwrap()[0].folder.name, "Biology");
    let old = Hub::open(&aside).unwrap();
    assert_eq!(old.folders().unwrap()[0].folder.name, "Chemistry");
}

#[test]
fn things_that_are_not_backups_are_refused_and_change_nothing() {
    let t = TempDir::new().unwrap();
    let junk = t.path().join("x.zip");
    std::fs::write(&junk, b"not a zip").unwrap();
    assert!(backup::inspect(&junk).is_err());

    // A zip with a path that tries to leave the folder.
    let evil = t.path().join("evil.zip");
    {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(std::fs::File::create(&evil).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("studyhub-backup.json", o).unwrap();
        z.write_all(br#"{"format":"studyhub-backup","created":1,"items":0,"files":0,"bytes":0,"schema":1}"#).unwrap();
        z.start_file("../escape.txt", o).unwrap();
        z.write_all(b"x").unwrap();
        z.finish().unwrap();
    }
    let dir = t.path().join("hub");
    assert!(backup::restore(&evil, &dir).is_err());
    assert!(!t.path().join("escape.txt").exists());
    assert!(!dir.join("library.db").exists());
}

#[test]
fn storage_adds_up() {
    let t = TempDir::new().unwrap();
    let hub = filled(&t.path().join("hub"));
    let s = hub.storage().unwrap();
    assert!(s.files >= 31);
    assert!(s.library > 0);
}
