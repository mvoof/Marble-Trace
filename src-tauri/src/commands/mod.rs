//! Tauri commands — thin wrappers over the telemetry state and runtime.
//!
//! Split by what they touch rather than kept in one list: a command file that
//! mixes the settings file, the telemetry feed, the track cache and the pit
//! broadcast makes every one of them harder to find, and hides that they need
//! entirely different state.

pub mod cars;
pub mod chat;
pub mod companions;
pub mod displays;
pub mod hotkeys;
pub mod input;
#[cfg(feature = "dev")]
pub mod perf;
pub mod pit;
pub mod remote;
pub mod settings;
pub mod stats;
pub mod telemetry;
pub mod track;
pub mod voice;
pub mod windows;

use tauri::ipc::Invoke;
use tauri::{generate_handler, Wry};

/// Every command the webviews can invoke. Adding one is an edit to its file
/// and to this list, nowhere else.
pub fn invoke_handler() -> impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static {
    generate_handler![
        voice::config::configure_voice_crew,
        voice::assets::voice_status,
        voice::config::move_voice_folder,
        voice::assets::install_voice_component,
        voice::assets::cancel_voice_download,
        voice::assets::import_voice_files,
        voice::assets::import_custom_voice,
        voice::assets::import_custom_voice_folder,
        voice::assets::remove_custom_voice,
        voice::assets::remove_voice_component,
        voice::pack::voice_pack,
        voice::pack::save_voice_pack,
        voice::pack::check_voice_draft,
        voice::pack::recognise_voice_sentence,
        voice::pack::generate_voice_lines,
        voice::preview::preview_voice_line,
        voice::preview::preview_voice_question,
        voice::preview::voice_test_ptt,
        voice::pack::export_voice_pack,
        voice::pack::import_voice_pack,
        voice::pack::export_voice_sheet,
        remote::start_remote_server,
        remote::stop_remote_server,
        remote::get_remote_server_info,
        remote::get_remote_devices,
        remote::publish_remote_snapshot,
        remote::publish_remote_control,
        remote::remote_screen_url,
        telemetry::start_telemetry_stream,
        telemetry::stop_telemetry_stream,
        telemetry::get_last_session_info,
        telemetry::set_telemetry_settings,
        telemetry::set_active_events,
        telemetry::set_remote_active_events,
        telemetry::clear_active_events,
        telemetry::clear_remote_active_events,
        telemetry::set_inspector_active,
        telemetry::get_inspector_frame,
        telemetry::get_inspector_raw_values,
        telemetry::get_raw_var_meta,
        telemetry::get_raw_session,
        telemetry::get_delivery_counters,
        telemetry::reset_delivery_counters,
        #[cfg(feature = "dev")]
        perf::get_perf_run,
        #[cfg(feature = "dev")]
        perf::submit_overlay_perf,
        telemetry::get_connection_status,
        track::delete_track_shape,
        track::get_cached_track_shape,
        track::reset_pit_lane_pct,
        track::get_active_reference_lap,
        track::delete_reference_lap,
        displays::list_display_names,
        windows::reassert_all_overlays_topmost,
        settings::log_settings_snapshot,
        settings::backup_settings_file,
        settings::load_settings,
        settings::save_settings,
        settings::read_track_rotations,
        settings::write_track_rotations,
        settings::delete_settings_file,
        settings::keep_last_good_settings,
        settings::last_good_settings_saved_at,
        settings::restore_last_good_settings,
        pit::run_pit_action,
        pit::set_pit_strategy,
        pit::toggle_pit_auto,
        chat::start_chat_stream,
        chat::stop_chat_stream,
        chat::set_chat_commands,
        chat::twitch_request_device_code,
        chat::twitch_poll_device_token,
        chat::twitch_has_client_id,
        chat::twitch_account,
        chat::twitch_sign_out,
        input::resolve_input_devices,
        input::set_input_polling_enabled,
        hotkeys::set_hotkey_bindings,
        hotkeys::set_hotkey_context,
        hotkeys::set_drag_mode,
        hotkeys::set_interact_mode,
        hotkeys::get_overlay_modes,
        companions::detect_companion_apps,
        companions::companion_app_statuses,
        companions::launch_companion_app,
        companions::close_companion_app,
        companions::close_companion_apps,
        companions::companion_app_icon,
        stats::get_stats_import_status,
        stats::get_recent_sessions,
        stats::get_sessions_page,
        stats::get_session_laps,
        stats::get_current_recording,
        stats::get_analysis_set,
        stats::delete_session,
        stats::add_analysis_laps,
        stats::remove_analysis_lap,
        stats::set_analysis_lap_color,
        stats::set_analysis_lap_visible,
        stats::set_analysis_reference,
        stats::load_analysis_laps,
        stats::unload_analysis,
        stats::get_lap_channels,
        stats::get_car_setup,
        stats::get_home_stats,
        stats::get_autolog_state,
        stats::enable_autolog,
        stats::set_stats_folder,
        stats::take_legacy_stats_folder,
        stats::reimport_stats,
        stats::stats_database_size,
        stats::stats_storage_date_bounds,
        stats::clear_stats_analysis,
        stats::delete_stats_files,
        stats::get_skipped_files,
        stats::get_known_cars,
        stats::export_sessions_csv,
        cars::get_car_catalogue
    ]
}
