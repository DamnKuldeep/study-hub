mod download;
mod llm;
mod speech;
mod commands;
mod state;
mod vault_protocol;
mod youtube;

use commands::{ai, annotations, backup, boot, canvas, export, library, search, settings, tags, thumbs, transcripts, video};
use state::AppState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .register_uri_scheme_protocol("vault", vault_protocol::handle)
        .setup(|app| {
            let config_file = app.path().app_config_dir()?.join("config.json");
            let state = AppState::new(config_file);
            if let Err(e) = state.load_saved() {
                eprintln!("could not open the saved hub: {e}");
            }
            app.manage(state);
            let ai_root = app.path().app_local_data_dir()?.join("ai");
            app.manage(speech::Speech::new(ai_root.clone()));
            app.manage(ai::Ai::new(ai_root));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            boot::boot_state,
            boot::complete_setup,
            library::list_folders,
            library::create_folder,
            library::rename_folder,
            library::set_folder_color,
            library::move_folder,
            library::trash_folder,
            library::list_items,
            library::recent_items,
            library::import_files,
            library::rename_item,
            library::move_item,
            library::set_item_status,
            library::trash_item,
            library::list_trash,
            library::restore_from_trash,
            library::empty_trash,
            library::create_page,
            library::read_page,
            library::save_page,
            library::duplicate_page,
            library::export_item,
            settings::get_setting,
            settings::set_setting,
            settings::secret_set,
            settings::secret_exists,
            settings::secret_clear,
            annotations::list_annotations,
            annotations::add_annotation,
            annotations::set_annotation_comment,
            annotations::set_annotation_color,
            annotations::set_annotation_data,
            annotations::delete_annotation,
            tags::tags,
            tags::item_tags,
            tags::add_tag,
            tags::remove_tag,
            tags::items_with_tag,
            ai::ai_status,
            ai::web_status,
            ai::ai_models,
            ai::ai_deliver_page,
            ai::ai_scan_info,
            ai::ai_read_scans,
            ai::ai_chat,
            ai::ai_stop,
            ai::ai_knowledge,
            ai::ai_ask,
            ai::ai_chat_for_scope,
            ai::ai_chat_open,
            ai::ai_chat_list,
            ai::ai_chat_rename,
            ai::ai_chat_delete,
            ai::ai_chat_set_scope,
            ai::ai_message_delete,
            ai::ai_scope_info,
            ai::ai_retrieve,
            transcripts::tools_status,
            transcripts::tools_install,
            transcripts::tools_cancel,
            transcripts::tools_remove,
            transcripts::transcript_media,
            transcripts::transcript_get,
            transcripts::transcript_delete,
            transcripts::transcript_make,
            transcripts::transcript_stop,
            search::search,
            search::unindexed_pdfs,
            search::index_document,
            search::open_externally,
            thumbs::fetch_thumbnails,
            video::import_youtube,
            video::preview_youtube,
            video::playlist_candidates,
            video::playlist_add,
            video::remove_playlist_video,
            video::get_item,
            video::playlist_videos,
            video::save_progress,
            video::set_read_to,
            video::list_notes,
            video::add_note,
            video::update_note,
            video::delete_note,
            video::set_note_anchor,
            export::save_export,
            backup::backup_create,
            backup::backup_inspect,
            backup::backup_restore,
            backup::storage_report,
            canvas::list_canvases,
            canvas::create_canvas,
            canvas::canvas_scene,
            canvas::save_canvas_draft,
            canvas::commit_canvas,
            canvas::discard_canvas,
            canvas::rename_canvas,
            canvas::delete_canvas,
            canvas::set_canvas_anchor,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Study Hub")
        .run(|_app, _event| {});
}
