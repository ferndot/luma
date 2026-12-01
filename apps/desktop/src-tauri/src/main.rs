mod logic;
mod secrets;

use logic::{AppState, StateView};
use std::sync::{Mutex, MutexGuard};
use tauri::{Manager, State};

type Shared = Mutex<AppState>;

fn lock(app: &Shared) -> Result<MutexGuard<'_, AppState>, String> {
    app.lock().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_state(app: State<'_, Shared>) -> Result<StateView, String> {
    let mut s = lock(&app)?;
    if logic::poll_discovery(&mut s) {
        logic::save_state(&s);
    }
    logic::poll_names(&mut s);
    Ok(logic::view(&s))
}

#[tauri::command]
fn create_group(app: State<'_, Shared>, name: String) -> Result<String, String> {
    let mut s = lock(&app)?;
    let id = logic::create_group(&mut s, &name)?;
    logic::save_state(&s);
    Ok(id)
}

#[tauri::command]
fn rename_group(app: State<'_, Shared>, id: String, name: String) -> Result<(), String> {
    let mut s = lock(&app)?;
    logic::rename_group(&mut s, &id, &name)?;
    logic::save_state(&s);
    Ok(())
}

#[tauri::command]
fn set_group_members(app: State<'_, Shared>, id: String, members: Vec<String>) -> Result<(), String> {
    let mut s = lock(&app)?;
    logic::set_group_members(&mut s, &id, &members)?;
    logic::save_state(&s);
    Ok(())
}

#[tauri::command]
fn set_group_position(app: State<'_, Shared>, id: String, device: String, x: f32, y: f32) -> Result<(), String> {
    let mut s = lock(&app)?;
    logic::set_group_position(&mut s, &id, &device, x, y)?;
    logic::save_state(&s);
    Ok(())
}

#[tauri::command]
fn start_group(app: State<'_, Shared>, id: String) -> Result<(), String> {
    let mut s = lock(&app)?;
    logic::start_group(&mut s, &id)
}

#[tauri::command]
fn light_device(app: State<'_, Shared>, group: String, device: String, color: [u8; 3]) -> Result<(), String> {
    let mut s = lock(&app)?;
    logic::light_device(&mut s, &group, &device, color)
}

#[tauri::command]
fn release_device(app: State<'_, Shared>, device: String) -> Result<(), String> {
    let mut s = lock(&app)?;
    logic::release_device(&mut s, &device);
    Ok(())
}

#[tauri::command]
fn delete_group(app: State<'_, Shared>, id: String) -> Result<(), String> {
    let mut s = lock(&app)?;
    logic::delete_group(&mut s, &id);
    logic::save_state(&s);
    Ok(())
}

#[tauri::command]
fn set_api_key(app: State<'_, Shared>, key: String) -> Result<(), String> {
    let mut s = lock(&app)?;
    logic::set_api_key(&mut s, &key)?;
    logic::save_state(&s);
    Ok(())
}

#[tauri::command]
fn add_subnet(app: State<'_, Shared>, subnet: String) -> Result<(), String> {
    let mut s = lock(&app)?;
    logic::add_subnet(&mut s, &subnet)?;
    logic::save_state(&s);
    Ok(())
}

#[tauri::command]
fn remove_subnet(app: State<'_, Shared>, subnet: String) -> Result<(), String> {
    let mut s = lock(&app)?;
    logic::remove_subnet(&mut s, &subnet);
    logic::save_state(&s);
    Ok(())
}

#[tauri::command]
fn save_effect(app: State<'_, Shared>, effect: logic::NamedEffect) -> Result<String, String> {
    let mut s = lock(&app)?;
    let id = logic::save_effect(&mut s, effect)?;
    logic::save_state(&s);
    Ok(id)
}

#[tauri::command]
fn reset_effect(app: State<'_, Shared>, id: String) -> Result<(), String> {
    let mut s = lock(&app)?;
    logic::reset_effect(&mut s, &id)?;
    logic::save_state(&s);
    Ok(())
}

#[tauri::command]
fn delete_effect(app: State<'_, Shared>, id: String) -> Result<(), String> {
    let mut s = lock(&app)?;
    logic::delete_effect(&mut s, &id)?;
    logic::save_state(&s);
    Ok(())
}

#[tauri::command]
fn play_effect(app: State<'_, Shared>, id: String) -> Result<(), String> {
    let mut s = lock(&app)?;
    logic::play_effect(&mut s, &id)
}

/// Previews for several effects in one call, so the UI draws all of them with one round trip per frame.
#[tauri::command]
fn preview_many(requests: Vec<logic::PreviewRequest>, t: f64) -> Vec<Vec<[u8; 3]>> {
    requests.iter().map(|r| logic::preview(&r.effect, t, r.cols, r.rows)).collect()
}

/// Logs in to Lepro and adds the account's lamps. Returns how many lamps were found.
#[tauri::command]
fn lepro_login(app: State<'_, Shared>, account: String, password: String, region: String) -> Result<usize, String> {
    let mut s = lock(&app)?;
    logic::lepro_login(&mut s, &account, &password, &region)
}

/// Removes the saved Lepro password from the credential store.
#[tauri::command]
fn lepro_forget_password(app: State<'_, Shared>) -> Result<(), String> {
    let mut s = lock(&app)?;
    logic::lepro_forget_password(&mut s)
}

#[tauri::command]
fn find_lights(app: State<'_, Shared>) -> Result<(), String> {
    let mut s = lock(&app)?;
    logic::begin_discovery(&mut s)
}

#[tauri::command]
fn set_selected(app: State<'_, Shared>, ips: Vec<String>) -> Result<(), String> {
    let mut s = lock(&app)?;
    logic::set_selected(&mut s, &ips);
    Ok(())
}

#[tauri::command]
fn start(app: State<'_, Shared>) -> Result<(), String> {
    let s = lock(&app)?;
    logic::start(&s)
}

#[tauri::command]
fn stop(app: State<'_, Shared>) -> Result<(), String> {
    let s = lock(&app)?;
    logic::stop(&s);
    Ok(())
}

fn main() {
    // Other crates here also use rustls, so set the default provider before any of them run.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    tauri::Builder::default()
        .setup(|app| {
            // Lights and added subnets from earlier runs are kept in the app's data folder.
            let store_path = app.path().app_data_dir().ok().map(|dir| dir.join("settings.json"));
            let saved = store_path.as_deref().map(logic::load_saved).unwrap_or_default();
            let mut state = AppState {
                store_path,
                remembered: saved.lights,
                custom_subnets: saved.subnets,
                api_key: secrets::get(secrets::GOVEE_KEY),
                groups: saved.groups,
                effects: logic::with_builtins(saved.effects),
                lepro_settings: saved.lepro,
                ..Default::default()
            };
            logic::begin_name_fetch(&mut state);
            app.manage(Mutex::new(state));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            save_effect,
            reset_effect,
            delete_effect,
            play_effect,
            preview_many,
            find_lights,
            lepro_login,
            lepro_forget_password,
            add_subnet,
            remove_subnet,
            set_api_key,
            create_group,
            rename_group,
            set_group_members,
            set_group_position,
            start_group,
            light_device,
            release_device,
            delete_group,
            set_selected,
            start,
            stop
        ])
        .run(tauri::generate_context!())
        .expect("error while running Luma");
}
