#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The window. Its pages are in ui/, what they may ask for is below.

mod desk;

use desk::Desk;
use mixed_search_core::{
    clients::Homes,
    config::{Store, Strategy},
};
use serde_json::Value;
use std::{path::PathBuf, time::Duration};
use tauri::{
    AppHandle, Emitter, Manager, State,
    menu::{Menu, MenuBuilder, SubmenuBuilder},
};

type Answer = Result<Value, String>;

#[tauri::command]
async fn state(desk: State<'_, Desk>) -> Answer {
    Ok(desk.state())
}
#[tauri::command]
async fn strategy(to: Strategy, desk: State<'_, Desk>) -> Answer {
    desk.strategy(to).map(|()| desk.state())
}
#[tauri::command]
async fn give(n: Option<usize>, desk: State<'_, Desk>) -> Answer {
    desk.give(n).map(|()| desk.state())
}
#[tauri::command]
async fn own(ids: Vec<String>, desk: State<'_, Desk>) -> Answer {
    desk.own(ids).map(|()| desk.state())
}
#[tauri::command]
async fn key(id: String, key: String, desk: State<'_, Desk>) -> Answer {
    desk.key(&id, &key).map(|()| desk.state())
}
#[tauri::command]
async fn address(id: String, address: String, desk: State<'_, Desk>) -> Answer {
    desk.address(&id, &address).map(|()| desk.state())
}
#[tauri::command]
async fn test(id: String, desk: State<'_, Desk>) -> Answer {
    Ok(desk.test(&id).await)
}
#[tauri::command]
async fn search(query: String, desk: State<'_, Desk>) -> Answer {
    Ok(desk.search(&query).await)
}
#[tauri::command]
async fn hush(id: String, off: bool, desk: State<'_, Desk>) -> Answer {
    desk.hush(&id, off).map(|()| desk.state())
}

/// One client, or every one there is.
#[tauri::command]
async fn connect(id: Option<String>, on: bool, app: AppHandle, desk: State<'_, Desk>) -> Answer {
    match &id {
        Some(id) => desk.connect(id, on),
        None => desk.connect_all(on),
    }?;
    if on {
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_secs(2)).await;
            if app.state::<Desk>().keep() {
                let _ = app.emit("changed", ());
            }
        });
    }
    Ok(desk.state())
}

/// A page found, or where a key is had, in the user's own browser. The address
/// came from a search: nothing but a web page is opened.
#[tauri::command]
async fn visit(url: String) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("只能打开网页".into());
    }
    open::that_detached(url).map_err(|_| "没能打开浏览器".into())
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let ours = SubmenuBuilder::new(app, "混合搜索").about_with_text("关于混合搜索", None).separator().hide_with_text("隐藏混合搜索").hide_others_with_text("隐藏其他").show_all_with_text("全部显示").separator().quit_with_text("退出混合搜索").build()?;
    let edit = SubmenuBuilder::new(app, "编辑").undo_with_text("撤销").redo_with_text("重做").separator().cut_with_text("剪切").copy_with_text("拷贝").paste_with_text("粘贴").select_all_with_text("全选").build()?;
    let window = SubmenuBuilder::new(app, "窗口").minimize_with_text("最小化").fullscreen_with_text("进入全屏幕").separator().close_window_with_text("关闭窗口").build()?;
    MenuBuilder::new(app).items(&[&ours, &edit, &window]).build()
}

/// The search program is next to this one, in the app as in the build folder.
fn program() -> PathBuf {
    let ours = std::env::current_exe().unwrap_or_default();
    ours.with_file_name(if cfg!(windows) { "mixed-search-mcp.exe" } else { "mixed-search-mcp" })
}

fn main() {
    tauri::Builder::default()
        .menu(menu)
        .manage(Desk::new(Store::default(), Homes::default(), program()))
        .invoke_handler(tauri::generate_handler![state, strategy, give, own, key, address, test, search, hush, connect, visit])
        .setup(|app| {
            app.state::<Desk>().update_program();
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the window can't be opened");
}
