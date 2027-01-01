//! What the menu of an application offers beyond its windows: its recent files
//! and tasks, and ending it.

use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    sync::{Mutex, PoisonError},
};

use serde::Serialize;
use tauri::{ipc::Response, State};

use crate::{
    applications::application_id,
    dock::DockState,
    platform::{
        jump_list::{self, Icon, Section},
        window_programs,
    },
    utils::{Error, Result},
};

#[derive(Serialize)]
pub struct JumpItemView {
    name: String,
    /// The same for the same picture. `null` without one.
    icon: Option<String>,
}

#[derive(Serialize)]
pub struct JumpSectionView {
    title: String,
    items: Vec<JumpItemView>,
}

/// What the open menu shows. Kept here so that the page can only name entries,
/// never say what they do.
#[derive(Default)]
pub struct JumpLists(Mutex<(String, Vec<Section>)>);

fn icon_id(icon: &Icon) -> String {
    let mut hasher = DefaultHasher::new();
    icon.hash(&mut hasher);
    format!("{:x}", hasher.finish())
}

fn view(sections: &[Section]) -> Vec<JumpSectionView> {
    sections
        .iter()
        .map(|section| JumpSectionView {
            title: section.title.clone(),
            items: section
                .items
                .iter()
                .map(|item| JumpItemView {
                    name: item.name.clone(),
                    icon: item.icon.as_ref().map(icon_id),
                })
                .collect(),
        })
        .collect()
}

/// Empty when the application has none, or when the user does not want them.
#[tauri::command(async)]
pub fn jump_list(
    dock: State<DockState>,
    lists: State<JumpLists>,
    id: String,
) -> Result<Vec<JumpSectionView>> {
    if !dock.preferences().jump_lists {
        return Ok(Vec::new());
    }
    let target = dock.identity(&id)?.target;
    let window = dock.window_of(application_id(&id));
    let sections = jump_list::read(target, window)?;
    let view = view(&sections);
    *lists.0.lock().unwrap_or_else(PoisonError::into_inner) = (id, sections);
    Ok(view)
}

/// Returns the bytes of a picture rather than JSON.
#[tauri::command(async)]
pub fn jump_icon(lists: State<JumpLists>, icon: String) -> Result<Response> {
    let found = {
        let lists = lists.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut icons = lists.1.iter().flat_map(|section| &section.items);
        icons.find_map(|item| item.icon.clone().filter(|known| icon_id(known) == icon))
    };
    let icon = found.ok_or_else(|| Error::Icon("the menu is closed".into()))?;
    Ok(Response::new(jump_list::icon(&icon)?))
}

#[tauri::command(async)]
pub fn open_jump_item(
    lists: State<JumpLists>,
    id: String,
    section: usize,
    item: usize,
) -> Result<()> {
    let action = {
        let lists = lists.0.lock().unwrap_or_else(PoisonError::into_inner);
        let sections = (lists.0 == id).then_some(&lists.1);
        let section = sections.and_then(|sections| sections.get(section));
        let item = section.and_then(|section| section.items.get(item));
        item.map(|item| item.action.clone())
            .ok_or(Error::JumpItem)?
    };
    jump_list::open(action)
}

fn windows_of(dock: &DockState, id: &str) -> Result<Vec<i64>> {
    let windows = dock.app(id)?.windows;
    Ok(windows.iter().map(|window| window.handle).collect())
}

/// Not for parts of Windows, nor for programs of an administrator.
#[tauri::command(async)]
pub fn can_end_app(dock: State<DockState>, id: String) -> Result<bool> {
    Ok(window_programs::can_end(&windows_of(&dock, &id)?))
}

/// Ends it without asking it. The page has asked the user.
#[tauri::command(async)]
pub fn end_app(dock: State<DockState>, id: String) -> Result<()> {
    window_programs::end(&windows_of(&dock, &id)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::jump_list::{Action, Item};

    #[test]
    fn the_page_sees_names_and_pictures_only() {
        let item = |icon: Option<Icon>| Item {
            name: "New window".into(),
            icon,
            file: Some("C:\\private.txt".into()),
            action: Action::Task {
                app: "a!b".into(),
                arguments: "secret".into(),
            },
        };
        let icon = || Some(Icon::Numbered("C:\\a.dll".into(), 1));
        let sections = [Section {
            title: "Tasks".into(),
            items: vec![item(icon()), item(icon()), item(None)],
        }];
        let view = serde_json::to_value(view(&sections)).unwrap();
        let items = view[0]["items"].as_array().unwrap();
        assert_eq!(items[0]["icon"], items[1]["icon"]);
        assert!(items[0]["icon"].is_string() && items[2]["icon"].is_null());
        let text = view.to_string();
        assert!(!text.contains("secret") && !text.contains("private"));
    }
}
