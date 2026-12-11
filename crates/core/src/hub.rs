//! `Hub` is the single entry point the app shell talks to. It owns the
//! database connection and the vault and delegates to the small modules.

use crate::library::playlists::{NewPlaylist, NewVideo};
use crate::knowledge::retrieve::{self, Passage, Scope};
use crate::knowledge::store::{self, Stats};
use crate::library::search::{self, Filter, Hit};
use crate::library::tags::{self, TagCount};
use crate::library::chats::{self, Chat, ChatMessage};
use crate::library::{scans, webcache};
use crate::library::transcripts::{self, MediaStatus, Segment, Transcript};
use crate::library::{annotations, canvases, folders, items, notes, pages, playlists, progress, thumbs, trash};
use std::collections::HashMap;
use crate::model::{Annotation, CanvasInfo, Folder, FolderNode, Item, Note, TrashEntry};
use crate::vault::Vault;
use crate::{db, settings, Result};
use rusqlite::Connection;
use std::path::{Path, PathBuf};

pub struct Hub {
    conn: Connection,
    vault: Vault,
    dir: PathBuf,
}

impl Hub {
    /// Open (or create) a hub in `dir`. Everything the app stores lives there.
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let vault = Vault::new(dir)?;
        let conn = db::open(&dir.join("library.db"))?;
        let hub = Self { conn, vault, dir: dir.to_path_buf() };
        trash::purge_expired(&hub.conn, &hub.vault)?;
        canvases::purge_stale_drafts(&hub.conn)?;
        canvases::fix_titles(&hub.conn)?;
        store::backfill(&hub.conn)?;
        Ok(hub)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Where a stored file lives, for serving it to the viewer.
    pub fn blob_path(&self, hash: &str, ext: Option<&str>) -> PathBuf {
        self.vault.blob_path(hash, ext)
    }

    pub fn file_path(&self, item: &Item) -> Option<PathBuf> {
        item.blob_hash.as_deref().map(|h| self.vault.blob_path(h, item.ext.as_deref()))
    }

    // folders
    pub fn folders(&self) -> Result<Vec<FolderNode>> {
        folders::list(&self.conn)
    }
    pub fn create_folder(&self, parent: Option<&str>, name: &str, color: Option<&str>) -> Result<Folder> {
        folders::create(&self.conn, parent, name, color)
    }
    pub fn rename_folder(&self, id: &str, name: &str) -> Result<Folder> {
        folders::rename(&self.conn, id, name)
    }
    pub fn set_folder_color(&self, id: &str, color: Option<&str>) -> Result<Folder> {
        folders::set_color(&self.conn, id, color)
    }
    pub fn move_folder(&self, id: &str, parent: Option<&str>) -> Result<Folder> {
        folders::move_to(&self.conn, id, parent)
    }

    // items
    pub fn import_file(&self, folder: Option<&str>, src: &Path) -> Result<Item> {
        items::import_file(&self.conn, &self.vault, folder, src)
    }
    // pages (Markdown documents written in the app)
    pub fn create_page(&self, folder: Option<&str>, title: &str, body: &str) -> Result<Item> {
        pages::create(&self.conn, &self.vault, folder, title, body)
    }
    pub fn read_page(&self, id: &str) -> Result<String> {
        pages::read(&self.conn, &self.vault, id)
    }
    pub fn save_page(&self, id: &str, body: &str) -> Result<Item> {
        pages::save(&self.conn, &self.vault, id, body)
    }
    pub fn duplicate_page(&self, id: &str) -> Result<Item> {
        pages::duplicate(&self.conn, &self.vault, id)
    }
    /// Copy an item's stored file to `dest` (a "Download" for any file).
    pub fn export_copy(&self, id: &str, dest: &Path) -> Result<()> {
        let item = items::get(&self.conn, id)?;
        let src = self.file_path(&item).ok_or_else(|| crate::Error::Invalid("This item has no file to save.".into()))?;
        std::fs::copy(src, dest)?;
        Ok(())
    }
    pub fn items_in(&self, folder: Option<&str>) -> Result<Vec<Item>> {
        items::list_in_folder(&self.conn, folder)
    }
    pub fn recent_items(&self, limit: i64) -> Result<Vec<Item>> {
        items::recent(&self.conn, limit)
    }
    pub fn rename_item(&self, id: &str, title: &str) -> Result<Item> {
        items::rename(&self.conn, id, title)
    }
    pub fn move_item(&self, id: &str, folder: Option<&str>) -> Result<Item> {
        items::move_to(&self.conn, id, folder)
    }
    pub fn set_status(&self, id: &str, status: &str) -> Result<Item> {
        items::set_status(&self.conn, id, status)
    }

    pub fn item(&self, id: &str) -> Result<Item> {
        items::get(&self.conn, id)
    }

    // playlists and progress
    pub fn add_playlist(&self, folder: Option<&str>, p: &NewPlaylist) -> Result<Item> {
        playlists::add_playlist(&self.conn, folder, p)
    }
    pub fn add_video(&self, folder: Option<&str>, url: &str, v: &NewVideo) -> Result<Item> {
        playlists::add_video(&self.conn, folder, url, v)
    }
    pub fn add_missing_videos(&self, playlist: &str, videos: &[NewVideo]) -> Result<usize> {
        playlists::add_missing(&self.conn, playlist, videos)
    }
    pub fn add_chosen_videos(&self, playlist: &str, add: &[NewVideo], leave_out: &[String]) -> Result<usize> {
        playlists::add_chosen(&self.conn, playlist, add, leave_out)
    }
    pub fn skip_videos(&self, playlist: &str, ids: &[String]) -> Result<()> {
        playlists::skip(&self.conn, playlist, ids)
    }
    pub fn playlist_skipped(&self, playlist: &str) -> Result<Vec<String>> {
        playlists::skipped(&self.conn, playlist)
    }
    pub fn playlist_known(&self, playlist: &str) -> Result<Vec<String>> {
        playlists::known(&self.conn, playlist)
    }
    pub fn remove_playlist_video(&self, video: &str) -> Result<()> {
        playlists::remove_video(&self.conn, video)
    }
    pub fn playlist_videos(&self, playlist: &str) -> Result<Vec<Item>> {
        playlists::videos(&self.conn, playlist)
    }
    pub fn save_progress(&self, id: &str, seconds: i64, duration: Option<i64>) -> Result<Item> {
        progress::save(&self.conn, id, seconds, duration)
    }

    // search
    pub fn search(&self, text: &str, limit: usize, filter: &Filter) -> Result<Vec<Hit>> {
        search::query(&self.conn, text, limit, filter)
    }
    pub fn is_indexed(&self, item: &str) -> Result<bool> {
        search::is_indexed(&self.conn, item)
    }
    pub fn index_pages(&self, item: &str, pages: &[(i64, String)]) -> Result<()> {
        search::index_pages(&self.conn, item, pages)
    }
    /// PDFs whose text hasn't been indexed yet.
    pub fn unindexed_pdfs(&self) -> Result<Vec<Item>> {
        let mut out = Vec::new();
        for it in items::all_of_kind(&self.conn, "pdf")? {
            // indexed before page information was kept: read once more so scanned pages are known
            if !search::is_indexed(&self.conn, &it.id)? || !scans::has_page_info(&self.conn, &it.id)? {
                out.push(it);
            }
        }
        Ok(out)
    }

    // the AI's knowledge base
    pub fn knowledge_stats(&self, model: &str) -> Result<Stats> {
        store::stats(&self.conn, model)
    }
    pub fn pending_passages(&self, model: &str, limit: usize) -> Result<Vec<(i64, String)>> {
        store::pending(&self.conn, model, limit)
    }
    pub fn save_vectors(&self, model: &str, vectors: &[(i64, Vec<f32>)]) -> Result<()> {
        store::save_vectors(&self.conn, model, vectors)
    }
    pub fn drop_other_vectors(&self, keep: &str) -> Result<()> {
        store::drop_other_models(&self.conn, keep)
    }
    pub fn retrieve(&self, text: &str, query_vec: Option<(&str, &[f32])>, scope: &Scope, k: usize) -> Result<Vec<Passage>> {
        retrieve::retrieve(&self.conn, text, query_vec, scope, k)
    }
    pub fn retrieve_many(&self, queries: &[retrieve::Query], scope: &Scope, k: usize) -> Result<Vec<Passage>> {
        retrieve::retrieve_many(&self.conn, queries, scope, k)
    }
    pub fn scope_info(&self, scope: &Scope) -> Result<retrieve::ScopeInfo> {
        retrieve::scope_info(&self.conn, scope)
    }
    pub fn sample_passages(&self, scope: &Scope, k: usize) -> Result<Vec<Passage>> {
        retrieve::sample(&self.conn, scope, k)
    }
    pub fn spread_passages(&self, item: &str, k: usize) -> Result<Vec<Passage>> {
        retrieve::spread(&self.conn, item, k)
    }
    pub fn scope_items(&self, scope: &Scope, limit: usize) -> Result<(Vec<retrieve::ScopeItem>, i64)> {
        retrieve::scope_items(&self.conn, scope, limit)
    }
    pub fn passages_from(&self, item: &str, anchor: &str, count: usize) -> Result<Vec<Passage>> {
        retrieve::passages_from(&self.conn, item, anchor, count)
    }
    pub fn passage_neighbours(&self, p: &Passage, each_side: usize) -> Result<Vec<Passage>> {
        retrieve::neighbours(&self.conn, p, each_side)
    }

    // chats with the AI
    pub fn create_chat(&self, scope: &Scope) -> Result<Chat> {
        chats::create(&self.conn, scope)
    }
    pub fn chat(&self, id: &str) -> Result<Chat> {
        chats::get(&self.conn, id)
    }
    pub fn chats(&self) -> Result<Vec<Chat>> {
        chats::list(&self.conn)
    }
    pub fn latest_chat_for(&self, scope: &Scope) -> Result<Option<Chat>> {
        chats::latest_for(&self.conn, scope)
    }
    pub fn rename_chat(&self, id: &str, title: &str) -> Result<()> {
        chats::rename(&self.conn, id, title)
    }
    pub fn set_chat_scope(&self, id: &str, scope: &Scope) -> Result<()> {
        chats::set_scope(&self.conn, id, scope)
    }
    pub fn delete_chat(&self, id: &str) -> Result<()> {
        chats::delete(&self.conn, id)
    }
    pub fn set_chat_summary(&self, id: &str, summary: &str, upto: i64) -> Result<()> {
        chats::set_summary(&self.conn, id, summary, upto)
    }
    pub fn chat_messages(&self, chat: &str) -> Result<Vec<ChatMessage>> {
        chats::messages(&self.conn, chat)
    }
    pub fn add_chat_message(&self, chat: &str, role: &str, content: &str, extra: &str) -> Result<ChatMessage> {
        chats::add_message(&self.conn, chat, role, content, extra)
    }
    pub fn update_chat_message(&self, id: &str, content: &str, extra: &str) -> Result<()> {
        chats::update_message(&self.conn, id, content, extra)
    }
    pub fn delete_chat_message(&self, id: &str) -> Result<()> {
        chats::delete_message(&self.conn, id)
    }

    // transcripts
    pub fn save_transcript(&self, item: &str, source: &str, lang: &str, segments: &[Segment]) -> Result<Transcript> {
        transcripts::save(&self.conn, item, source, lang, segments)
    }
    pub fn transcript(&self, item: &str) -> Result<Option<Transcript>> {
        transcripts::get(&self.conn, item)
    }
    pub fn delete_transcript(&self, item: &str) -> Result<()> {
        transcripts::delete(&self.conn, item)
    }
    /// Videos and recordings inside a scope, with whether each has a transcript.
    pub fn media_in(&self, scope: &Scope) -> Result<Vec<MediaStatus>> {
        retrieve::scope_media(&self.conn, scope)
    }

    // scanned pages
    pub fn scan_info(&self, item: &str) -> Result<scans::ScanInfo> {
        scans::info(&self.conn, item)
    }
    pub fn save_ocr(&self, item: &str, page: i64, text: &str) -> Result<()> {
        scans::save_ocr(&self.conn, item, page, text)
    }

    // web pages
    pub fn cached_page(&self, url: &str, max_age: i64) -> Option<(String, String)> {
        webcache::cached_page(&self.conn, url, max_age)
    }
    pub fn store_page(&self, url: &str, title: &str, body: &str) -> Result<()> {
        webcache::store_page(&self.conn, url, title, body)
    }

    // PDF marks
    pub fn annotations(&self, item: &str) -> Result<Vec<Annotation>> {
        annotations::list(&self.conn, item)
    }
    pub fn add_annotation(&self, item: &str, page: i64, kind: &str, color: &str, data: &str) -> Result<Annotation> {
        annotations::add(&self.conn, item, page, kind, color, data)
    }
    pub fn set_annotation_comment(&self, id: &str, comment: &str) -> Result<Annotation> {
        annotations::set_comment(&self.conn, id, comment)
    }
    pub fn set_annotation_data(&self, id: &str, data: &str) -> Result<Annotation> {
        annotations::set_data(&self.conn, id, data)
    }
    pub fn set_annotation_color(&self, id: &str, color: &str) -> Result<Annotation> {
        annotations::set_color(&self.conn, id, color)
    }
    pub fn delete_annotation(&self, id: &str) -> Result<()> {
        annotations::delete(&self.conn, id)
    }

    // thumbnails
    pub fn missing_thumbnails(&self, limit: i64) -> Result<Vec<(String, String)>> {
        thumbs::missing(&self.conn, limit)
    }
    pub fn set_thumbnail(&self, item: &str, jpeg: &[u8]) -> Result<()> {
        thumbs::set(&self.conn, &self.vault, item, jpeg)
    }

    pub fn set_read_to(&self, id: &str, page: i64) -> Result<Item> {
        progress::set_read_to(&self.conn, id, page)
    }

    // notes
    pub fn notes(&self, item: &str) -> Result<Vec<Note>> {
        notes::list(&self.conn, item)
    }
    pub fn add_note(&self, item: &str, anchor: Option<&str>, body: &str) -> Result<Note> {
        notes::add(&self.conn, item, anchor, body)
    }
    pub fn update_note(&self, id: &str, body: &str) -> Result<Note> {
        notes::update(&self.conn, id, body)
    }
    pub fn set_note_anchor(&self, id: &str, anchor: Option<&str>) -> Result<Note> {
        notes::set_anchor(&self.conn, id, anchor)
    }
    pub fn delete_note(&self, id: &str) -> Result<()> {
        notes::delete(&self.conn, id)
    }

    // canvases
    pub fn canvases(&self, item: &str) -> Result<Vec<CanvasInfo>> {
        canvases::list(&self.conn, item)
    }
    pub fn create_canvas(&self, item: &str, anchor: Option<&str>, title: &str) -> Result<CanvasInfo> {
        canvases::create(&self.conn, item, anchor, title)
    }
    pub fn canvas_scene(&self, id: &str) -> Result<String> {
        canvases::scene(&self.conn, id)
    }
    pub fn save_canvas_draft(&self, id: &str, scene: &str) -> Result<()> {
        canvases::save_draft(&self.conn, id, scene)
    }
    pub fn commit_canvas(&self, id: &str, title: Option<&str>) -> Result<CanvasInfo> {
        canvases::commit(&self.conn, id, title)
    }
    pub fn discard_canvas(&self, id: &str) -> Result<()> {
        canvases::discard(&self.conn, id)
    }
    pub fn rename_canvas(&self, id: &str, title: &str) -> Result<CanvasInfo> {
        canvases::rename(&self.conn, id, title)
    }
    pub fn set_canvas_anchor(&self, id: &str, anchor: Option<&str>) -> Result<CanvasInfo> {
        canvases::set_anchor(&self.conn, id, anchor)
    }
    pub fn delete_canvas(&self, id: &str) -> Result<()> {
        canvases::delete(&self.conn, id)
    }

    // trash
    pub fn trash_folder(&self, id: &str) -> Result<()> {
        trash::trash_folder(&self.conn, id)
    }
    pub fn trash_item(&self, id: &str) -> Result<()> {
        trash::trash_item(&self.conn, id)
    }
    pub fn trash_list(&self) -> Result<Vec<TrashEntry>> {
        trash::list(&self.conn)
    }
    pub fn restore(&self, batch: &str) -> Result<()> {
        trash::restore(&self.conn, batch)
    }
    pub fn empty_trash(&self) -> Result<usize> {
        trash::empty(&self.conn, &self.vault)
    }

    // tags
    pub fn tags(&self) -> Result<Vec<TagCount>> {
        tags::all(&self.conn)
    }
    pub fn item_tags(&self) -> Result<HashMap<String, Vec<String>>> {
        tags::by_item(&self.conn)
    }
    pub fn add_tag(&self, item: &str, name: &str) -> Result<Vec<String>> {
        tags::add(&self.conn, item, name)
    }
    pub fn remove_tag(&self, item: &str, name: &str) -> Result<Vec<String>> {
        tags::remove(&self.conn, item, name)
    }
    pub fn items_with_tag(&self, name: &str) -> Result<Vec<Item>> {
        tags::items_with(&self.conn, name)
    }

    // settings
    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        settings::get(&self.conn, key)
    }
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        settings::set(&self.conn, key, value)
    }

    // backup
    pub fn prepare_backup(&self) -> Result<crate::backup::Prepared> {
        crate::backup::prepare(&self.conn, &self.dir)
    }
    pub fn write_backup(&self, dest: &Path) -> Result<crate::backup::Manifest> {
        self.prepare_backup()?.write(dest)
    }
    pub fn storage(&self) -> Result<crate::backup::Storage> {
        crate::backup::storage(&self.conn, &self.dir)
    }
}
