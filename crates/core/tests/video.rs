use studyhub_core::library::playlists::{NewPlaylist, NewVideo};
use studyhub_core::youtube::{parse_iso_duration, parse_link, Link};
use studyhub_core::Hub;
use tempfile::TempDir;

fn hub() -> (TempDir, Hub) {
    let dir = TempDir::new().unwrap();
    let hub = Hub::open(&dir.path().join("hub")).unwrap();
    (dir, hub)
}

fn video(id: &str, secs: i64) -> NewVideo {
    NewVideo { external_id: id.into(), title: format!("Lecture {id}"), duration: secs }
}

fn playlist(ids: &[&str]) -> NewPlaylist {
    NewPlaylist {
        external_id: "PL1".into(),
        title: "Linear Algebra".into(),
        url: "https://www.youtube.com/playlist?list=PL1".into(),
        videos: ids.iter().map(|i| video(i, 600)).collect(),
    }
}

#[test]
fn links_are_understood() {
    assert_eq!(parse_link("https://www.youtube.com/playlist?list=PLabc_1-2"), Some(Link::Playlist("PLabc_1-2".into())));
    assert_eq!(parse_link("https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PLxyz"), Some(Link::Playlist("PLxyz".into())));
    assert_eq!(parse_link("https://youtu.be/dQw4w9WgXcQ?t=5"), Some(Link::Video("dQw4w9WgXcQ".into())));
    assert_eq!(parse_link("https://m.youtube.com/watch?v=abc123"), Some(Link::Video("abc123".into())));
    assert_eq!(parse_link("https://example.com/watch?v=abc"), None);
    assert_eq!(parse_link("hello"), None);
}

#[test]
fn durations_parse() {
    assert_eq!(parse_iso_duration("PT1H2M3S"), 3723);
    assert_eq!(parse_iso_duration("PT45S"), 45);
    assert_eq!(parse_iso_duration("PT10M"), 600);
    assert_eq!(parse_iso_duration("P0D"), 0);
    assert_eq!(parse_iso_duration("junk"), 0);
}

#[test]
fn playlist_hides_its_videos_and_tracks_progress() {
    let (_d, hub) = hub();
    let f = hub.create_folder(None, "Maths", None).unwrap();
    let pl = hub.add_playlist(Some(&f.id), &playlist(&["a", "b", "c"])).unwrap();

    // Only the playlist shows in the folder; its videos live inside it.
    assert_eq!(hub.items_in(Some(&f.id)).unwrap().len(), 1);
    assert_eq!(hub.folders().unwrap()[0].item_count, 1);
    let vids = hub.playlist_videos(&pl.id).unwrap();
    assert_eq!(vids.len(), 3);
    assert_eq!(vids[0].external_id.as_deref(), Some("a"));

    let v = hub.save_progress(&vids[0].id, 120, None).unwrap();
    assert_eq!((v.status.as_str(), v.progress), ("reading", 120));
    let v = hub.save_progress(&vids[0].id, 580, None).unwrap();
    assert_eq!(v.status, "done");
    // Replaying a finished video keeps it done.
    let v = hub.save_progress(&vids[0].id, 10, None).unwrap();
    assert_eq!(v.status, "done");

    let pl = hub.item(&pl.id).unwrap();
    assert_eq!((pl.child_count, pl.child_done), (3, 1));
}

#[test]
fn syncing_adds_only_new_videos() {
    let (_d, hub) = hub();
    let pl = hub.add_playlist(None, &playlist(&["a", "b"])).unwrap();
    let added = hub.add_missing_videos(&pl.id, &[video("a", 600), video("b", 600), video("c", 600)]).unwrap();
    assert_eq!(added, 1);
    assert_eq!(hub.playlist_videos(&pl.id).unwrap().len(), 3);
}

#[test]
fn trashing_a_playlist_takes_its_videos_and_restores_them() {
    let (_d, hub) = hub();
    let pl = hub.add_playlist(None, &playlist(&["a", "b"])).unwrap();
    hub.trash_item(&pl.id).unwrap();
    assert_eq!(hub.trash_list().unwrap().len(), 1);
    assert!(hub.playlist_videos(&pl.id).unwrap().is_empty());
    hub.restore(&pl.id).unwrap();
    assert_eq!(hub.playlist_videos(&pl.id).unwrap().len(), 2);
}

#[test]
fn moving_a_playlist_moves_its_videos() {
    let (_d, hub) = hub();
    let f = hub.create_folder(None, "X", None).unwrap();
    let pl = hub.add_playlist(None, &playlist(&["a"])).unwrap();
    hub.move_item(&pl.id, Some(&f.id)).unwrap();
    let v = &hub.playlist_videos(&pl.id).unwrap()[0];
    assert_eq!(v.folder_id.as_deref(), Some(f.id.as_str()));
}

#[test]
fn notes_are_ordered_by_position_and_validated() {
    let (_d, hub) = hub();
    let pl = hub.add_playlist(None, &playlist(&["a"])).unwrap();
    let v = hub.playlist_videos(&pl.id).unwrap().remove(0);
    hub.add_note(&v.id, Some("t:300"), "later").unwrap();
    hub.add_note(&v.id, Some("t:30"), "early").unwrap();
    let general = hub.add_note(&v.id, None, "overall").unwrap();
    let list = hub.notes(&v.id).unwrap();
    assert_eq!(list.iter().map(|n| n.body.as_str()).collect::<Vec<_>>(), ["overall", "early", "later"]);
    assert!(hub.add_note(&v.id, None, "   ").is_err());
    hub.update_note(&general.id, "edited").unwrap();
    hub.delete_note(&general.id).unwrap();
    assert_eq!(hub.notes(&v.id).unwrap().len(), 2);
}

#[test]
fn canvases_are_drafts_until_saved() {
    let (_d, hub) = hub();
    let pl = hub.add_playlist(None, &playlist(&["a"])).unwrap();
    let v = hub.playlist_videos(&pl.id).unwrap().remove(0);
    let scene = r#"{"elements":[{"id":"x","version":1}],"files":{}}"#;

    let c = hub.create_canvas(&v.id, Some("t:300"), "").unwrap();
    assert!(!c.saved && !c.dirty);
    // A blank canvas can't be saved.
    assert!(hub.commit_canvas(&c.id, None).is_err());

    hub.save_canvas_draft(&c.id, scene).unwrap();
    assert!(hub.canvases(&v.id).unwrap()[0].dirty);
    assert!(hub.canvas_scene(&c.id).unwrap().contains("\"x\""));
    assert!(hub.save_canvas_draft(&c.id, "not json").is_err());

    let saved = hub.commit_canvas(&c.id, Some("Proof")).unwrap();
    assert!(saved.saved && !saved.dirty);
    assert_eq!(saved.title, "Proof");

    // Editing a saved canvas keeps the saved version until Save; Discard reverts.
    hub.save_canvas_draft(&c.id, r#"{"elements":[],"files":{}}"#).unwrap();
    assert!(hub.canvases(&v.id).unwrap()[0].dirty);
    hub.discard_canvas(&c.id).unwrap();
    assert!(hub.canvas_scene(&c.id).unwrap().contains("\"x\""));

    // Discarding a never-saved canvas removes it.
    let d = hub.create_canvas(&v.id, None, "").unwrap();
    hub.discard_canvas(&d.id).unwrap();
    assert_eq!(hub.canvases(&v.id).unwrap().len(), 1);
}

#[test]
fn canvases_are_ordered_summary_first_then_by_pin() {
    let (_d, hub) = hub();
    let pl = hub.add_playlist(None, &playlist(&["a"])).unwrap();
    let v = hub.playlist_videos(&pl.id).unwrap().remove(0);
    let late = hub.create_canvas(&v.id, Some("t:300"), "late").unwrap();
    let early = hub.create_canvas(&v.id, Some("t:20"), "early").unwrap();
    let summary = hub.create_canvas(&v.id, None, "summary").unwrap();
    let ids: Vec<_> = hub.canvases(&v.id).unwrap().into_iter().map(|c| c.id).collect();
    assert_eq!(ids, [summary.id, early.id.clone(), late.id]);
    hub.rename_canvas(&early.id, "Intro").unwrap();
    hub.delete_canvas(&early.id).unwrap();
    assert_eq!(hub.canvases(&v.id).unwrap().len(), 2);
}

#[test]
fn anchors_can_be_changed_and_are_validated() {
    let (_d, hub) = hub();
    let pl = hub.add_playlist(None, &playlist(&["a"])).unwrap();
    let v = hub.playlist_videos(&pl.id).unwrap().remove(0);

    let note = hub.add_note(&v.id, Some("t:30"), "x").unwrap();
    assert_eq!(hub.set_note_anchor(&note.id, Some("t:95")).unwrap().anchor.as_deref(), Some("t:95"));
    assert_eq!(hub.set_note_anchor(&note.id, None).unwrap().anchor, None);
    assert!(hub.set_note_anchor(&note.id, Some("later")).is_err());
    assert!(hub.add_note(&v.id, Some("t:-5"), "bad").is_err());

    let c = hub.create_canvas(&v.id, Some("t:10"), "").unwrap();
    assert_eq!(hub.set_canvas_anchor(&c.id, None).unwrap().anchor, None); // becomes a summary canvas
    assert_eq!(hub.set_canvas_anchor(&c.id, Some("p:3")).unwrap().anchor.as_deref(), Some("p:3"));
    assert!(hub.set_canvas_anchor(&c.id, Some("t:1x")).is_err());
}

#[test]
fn canvas_names_are_unique_per_video() {
    let (_d, hub) = hub();
    let v = hub.add_video(None, "u", &video("a", 60)).unwrap();
    let w = hub.add_video(None, "u", &video("b", 60)).unwrap();

    // Blank names get the next free default.
    let a = hub.create_canvas(&v.id, None, "").unwrap();
    let b = hub.create_canvas(&v.id, None, "").unwrap();
    let c = hub.create_canvas(&v.id, None, "  ").unwrap();
    assert_eq!((a.title.as_str(), b.title.as_str(), c.title.as_str()), ("New canvas", "New canvas 2", "New canvas 3"));
    // Another video has its own names.
    assert_eq!(hub.create_canvas(&w.id, None, "").unwrap().title, "New canvas");

    // Naming or renaming to a taken name fails, ignoring case and spacing.
    assert!(hub.create_canvas(&v.id, None, " new CANVAS ").is_err());
    assert!(hub.rename_canvas(&b.id, "new canvas").is_err());
    assert!(hub.rename_canvas(&b.id, " ").is_err());
    assert_eq!(hub.rename_canvas(&b.id, "Proof").unwrap().title, "Proof");
    // Keeping its own name is fine; so is saving under a name nobody has.
    assert_eq!(hub.rename_canvas(&b.id, "proof").unwrap().title, "proof");
    hub.save_canvas_draft(&a.id, r#"{"elements":[{"id":"x","isDeleted":false}],"files":{}}"#).unwrap();
    assert!(hub.commit_canvas(&a.id, Some("PROOF")).is_err());
    assert_eq!(hub.commit_canvas(&a.id, Some("Idea")).unwrap().title, "Idea");
    // A freed name is the next default again.
    hub.delete_canvas(&a.id).unwrap();
    assert_eq!(hub.create_canvas(&v.id, None, "").unwrap().title, "New canvas");
}

#[test]
fn thumbnails_attach_to_videos_and_their_playlist() {
    let (_d, hub) = hub();
    let pl = playlist(&["a", "b"]);
    let p = hub.add_playlist(None, &pl).unwrap();
    let missing = hub.missing_thumbnails(10).unwrap();
    assert_eq!(missing.len(), 2);

    assert!(hub.set_thumbnail(&missing[0].0, b"not a jpeg").is_err());
    let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3];
    hub.set_thumbnail(&missing[0].0, &jpeg).unwrap();
    assert_eq!(hub.missing_thumbnails(10).unwrap().len(), 1);
    // The playlist shows a video's picture.
    assert!(hub.item(&p.id).unwrap().thumb_hash.is_some());
    // Same picture twice is stored once and survives until nothing uses it.
    hub.set_thumbnail(&missing[1].0, &jpeg).unwrap();
    assert!(hub.missing_thumbnails(10).unwrap().is_empty());
}

#[test]
fn choosing_videos_removing_them_and_bringing_them_back() {
    let (_d, hub) = hub();
    // Only "a" was picked at import; "b" was left out.
    let pl = hub.add_playlist(None, &playlist(&["a"])).unwrap();
    hub.skip_videos(&pl.id, &["b".into()]).unwrap();
    assert_eq!(hub.playlist_skipped(&pl.id).unwrap(), vec!["b".to_string()]);
    assert_eq!(hub.playlist_known(&pl.id).unwrap(), vec!["a".to_string()]);

    // Later "b" is chosen and "c" is left out.
    assert_eq!(hub.add_chosen_videos(&pl.id, &[video("b", 600)], &["c".into()]).unwrap(), 1);
    assert_eq!(hub.playlist_skipped(&pl.id).unwrap(), vec!["c".to_string()]);
    let vids = hub.playlist_videos(&pl.id).unwrap();
    assert_eq!(vids.len(), 2);
    // Choosing a video that is already there changes nothing.
    assert_eq!(hub.add_chosen_videos(&pl.id, &[video("b", 600)], &[]).unwrap(), 0);

    // Removing "b" trashes it and remembers it was left out, so it is not offered as new.
    hub.save_progress(&vids[1].id, 90, None).unwrap();
    hub.remove_playlist_video(&vids[1].id).unwrap();
    assert_eq!(hub.playlist_videos(&pl.id).unwrap().len(), 1);
    assert!(hub.playlist_skipped(&pl.id).unwrap().contains(&"b".to_string()));
    assert!(hub.playlist_known(&pl.id).unwrap().contains(&"b".to_string()));

    // Choosing it again restores the same video, with its progress.
    assert_eq!(hub.add_chosen_videos(&pl.id, &[video("b", 600)], &[]).unwrap(), 1);
    let again = hub.playlist_videos(&pl.id).unwrap();
    assert_eq!(again.len(), 2);
    assert_eq!(again[1].id, vids[1].id);
    assert_eq!(again[1].progress, 90);
    assert!(!hub.playlist_skipped(&pl.id).unwrap().contains(&"b".to_string()));
}
