use studyhub_core::{Error, Hub};
use std::fs;
use tempfile::TempDir;

fn hub() -> (TempDir, Hub) {
    let dir = TempDir::new().unwrap();
    let hub = Hub::open(&dir.path().join("hub")).unwrap();
    (dir, hub)
}

fn sample(dir: &TempDir, name: &str, body: &str) -> std::path::PathBuf {
    let p = dir.path().join(name);
    fs::write(&p, body).unwrap();
    p
}

#[test]
fn folders_nest_rename_and_reject_duplicates() {
    let (_d, hub) = hub();
    let ml = hub.create_folder(None, "Machine Learning", Some("#3B5BDB")).unwrap();
    let courses = hub.create_folder(Some(&ml.id), "Courses", None).unwrap();
    assert_eq!(courses.parent_id.as_deref(), Some(ml.id.as_str()));

    assert!(matches!(hub.create_folder(Some(&ml.id), "courses", None), Err(Error::Invalid(_))));
    assert!(matches!(hub.create_folder(None, "   ", None), Err(Error::Invalid(_))));

    let renamed = hub.rename_folder(&courses.id, "Video courses").unwrap();
    assert_eq!(renamed.name, "Video courses");
    assert_eq!(hub.folders().unwrap().len(), 2);
}

#[test]
fn a_folder_cannot_move_into_itself_or_its_children() {
    let (_d, hub) = hub();
    let a = hub.create_folder(None, "A", None).unwrap();
    let b = hub.create_folder(Some(&a.id), "B", None).unwrap();
    assert!(hub.move_folder(&a.id, Some(&b.id)).is_err());
    assert!(hub.move_folder(&a.id, Some(&a.id)).is_err());
    assert!(hub.move_folder(&b.id, None).is_ok());
}

#[test]
fn import_copies_into_the_vault_and_survives_deleting_the_original() {
    let (d, hub) = hub();
    let src = sample(&d, "paper.pdf", "fake pdf bytes");
    let item = hub.import_file(None, &src).unwrap();
    assert_eq!(item.kind, "pdf");
    assert_eq!(item.title, "paper");

    fs::remove_file(&src).unwrap();
    let stored = hub.file_path(&item).unwrap();
    assert_eq!(fs::read_to_string(stored).unwrap(), "fake pdf bytes");
}

#[test]
fn identical_files_are_stored_once() {
    let (d, hub) = hub();
    let a = hub.import_file(None, &sample(&d, "a.txt", "same")).unwrap();
    let b = hub.import_file(None, &sample(&d, "b.txt", "same")).unwrap();
    assert_eq!(a.blob_hash, b.blob_hash);
    assert_ne!(a.id, b.id);
}

#[test]
fn trashing_a_folder_takes_its_contents_and_restore_brings_them_back() {
    let (d, hub) = hub();
    let ml = hub.create_folder(None, "ML", None).unwrap();
    let sub = hub.create_folder(Some(&ml.id), "Papers", None).unwrap();
    hub.import_file(Some(&sub.id), &sample(&d, "x.md", "hello")).unwrap();

    hub.trash_folder(&ml.id).unwrap();
    assert!(hub.folders().unwrap().is_empty());
    assert!(hub.recent_items(10).unwrap().is_empty());
    assert_eq!(hub.trash_list().unwrap().len(), 1);

    hub.restore(&ml.id).unwrap();
    assert_eq!(hub.folders().unwrap().len(), 2);
    assert_eq!(hub.items_in(Some(&sub.id)).unwrap().len(), 1);
    assert!(hub.trash_list().unwrap().is_empty());
}

#[test]
fn restoring_into_a_trashed_parent_lands_at_the_top_level() {
    let (_d, hub) = hub();
    let a = hub.create_folder(None, "A", None).unwrap();
    let b = hub.create_folder(Some(&a.id), "B", None).unwrap();
    hub.trash_folder(&b.id).unwrap();
    hub.trash_folder(&a.id).unwrap();
    hub.restore(&b.id).unwrap();
    let live = hub.folders().unwrap();
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].folder.parent_id, None);
}

#[test]
fn emptying_the_trash_deletes_unused_files_but_keeps_shared_ones() {
    let (d, hub) = hub();
    let keep = hub.import_file(None, &sample(&d, "keep.txt", "shared")).unwrap();
    let gone = hub.import_file(None, &sample(&d, "gone.txt", "shared")).unwrap();
    let unique = hub.import_file(None, &sample(&d, "u.txt", "unique")).unwrap();
    let unique_path = hub.file_path(&unique).unwrap();

    hub.trash_item(&gone.id).unwrap();
    hub.trash_item(&unique.id).unwrap();
    assert_eq!(hub.empty_trash().unwrap(), 2);

    assert!(hub.file_path(&keep).unwrap().exists(), "shared blob must stay");
    assert!(!unique_path.exists(), "orphan blob must be deleted");
}

#[test]
fn settings_round_trip_and_status_is_validated() {
    let (d, hub) = hub();
    assert_eq!(hub.setting("ai_mode").unwrap(), None);
    hub.set_setting("ai_mode", "local").unwrap();
    hub.set_setting("ai_mode", "router").unwrap();
    assert_eq!(hub.setting("ai_mode").unwrap().as_deref(), Some("router"));

    let item = hub.import_file(None, &sample(&d, "n.md", "x")).unwrap();
    assert_eq!(hub.set_status(&item.id, "done").unwrap().status, "done");
    assert!(hub.set_status(&item.id, "weird").is_err());
}

#[test]
fn audio_and_video_files_get_their_own_kind() {
    let (d, hub) = hub();
    for (name, kind) in [("lecture.mp4", "media"), ("talk.MP3", "media"), ("notes.xyz", "other")] {
        let p = d.path().join(name);
        fs::write(&p, name.as_bytes()).unwrap();
        assert_eq!(hub.import_file(None, &p).unwrap().kind, kind, "{name}");
    }
}

#[test]
fn pages_are_created_edited_found_and_do_not_pile_up_old_versions() {
    let (_d, hub) = hub();
    let f = hub.create_folder(None, "Notes", None).unwrap();
    let page = hub.create_page(Some(&f.id), "  ", "# Gradients\n\nchain rule").unwrap();
    assert_eq!(page.title, "Untitled");
    assert_eq!(page.kind, "text");
    assert_eq!(page.ext.as_deref(), Some("md"));
    assert_eq!(hub.read_page(&page.id).unwrap(), "# Gradients\n\nchain rule");

    let v1 = hub.blob_path(page.blob_hash.as_deref().unwrap(), Some("md"));
    let saved = hub.save_page(&page.id, "# Gradients\n\nbackpropagation uses the chain rule").unwrap();
    assert_ne!(saved.blob_hash, page.blob_hash);
    assert!(!v1.exists(), "the replaced version is removed");
    assert_eq!(hub.read_page(&page.id).unwrap(), "# Gradients\n\nbackpropagation uses the chain rule");
    assert!(hub.items_in(Some(&f.id)).unwrap().iter().any(|i| i.id == page.id));

    // new words are searchable straight away
    let hits = hub.search("backpropagation", 10, &Default::default()).unwrap();
    assert!(hits.iter().any(|h| h.item_id == page.id));

    // two pages with identical text share a file; editing one must not break the other
    let twin = hub.duplicate_page(&page.id).unwrap();
    assert_eq!(twin.title, "Untitled (copy)");
    hub.save_page(&page.id, "changed").unwrap();
    assert_eq!(hub.read_page(&twin.id).unwrap(), "# Gradients\n\nbackpropagation uses the chain rule");
}

#[test]
fn only_markdown_pages_can_be_written_to() {
    let (d, hub) = hub();
    let txt = hub.import_file(None, &sample(&d, "a.txt", "plain")).unwrap();
    assert!(hub.save_page(&txt.id, "x").is_err());
    let md = hub.import_file(None, &sample(&d, "b.md", "# hi")).unwrap();
    assert!(hub.save_page(&md.id, "# hello").is_ok());
    let big = "x".repeat(4_000_001);
    assert!(hub.save_page(&md.id, &big).is_err());
}

#[test]
fn a_stored_file_can_be_copied_out() {
    let (d, hub) = hub();
    let md = hub.import_file(None, &sample(&d, "c.md", "# out")).unwrap();
    let dest = d.path().join("copy.md");
    hub.export_copy(&md.id, &dest).unwrap();
    assert_eq!(fs::read_to_string(dest).unwrap(), "# out");
}
