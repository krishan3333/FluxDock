//! Programs that use the notification area: those that handed in an icon, and
//! those on the list Windows keeps for its own settings page.

use std::{
    collections::{HashMap, HashSet},
    mem::size_of,
    path::{Path, PathBuf},
};

use windows::{
    core::GUID,
    Win32::{
        Foundation::CloseHandle,
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
        UI::Shell::{SHGetKnownFolderPath, KF_FLAG_DEFAULT},
    },
};

use super::{
    actions::end_process,
    com::{take_string, ComGuard},
    identity::{process_details, Resolver},
    notify_area::LiveIcon,
    registry,
};
use crate::{
    applications::AppIdentity,
    utils::{Error, Result},
};

const LIST: &str = "Control Panel\\NotifyIconSettings";
/// These run other people's programs, so finding one says nothing.
const HOSTS: [&str; 8] = [
    "python.exe",
    "pythonw.exe",
    "node.exe",
    "java.exe",
    "javaw.exe",
    "powershell.exe",
    "cmd.exe",
    "rundll32.exe",
];

/// Remembers answers, because asking the shell for names is slow.
#[derive(Default)]
pub struct Finder {
    resolver: Resolver,
}

pub struct Entry {
    pub app: AppIdentity,
    pub running: bool,
    /// Its icon, if it handed one in. A program may have several.
    pub icon: Option<LiveIcon>,
}

impl Finder {
    /// Programs that are running, then ones that could be. Not for the main
    /// thread.
    pub fn find(&mut self, icons: Vec<LiveIcon>) -> Result<Vec<Entry>> {
        let _com = ComGuard::new();
        let paths = registered();
        let mut found: Vec<Entry> = Vec::new();
        for icon in icons {
            let (path, id) = process_details(icon.process);
            let vague = path.as_deref().is_some_and(is_vague);
            let Some(mut app) = self.resolver.resolve(id, path) else {
                continue;
            };
            if let Some(line) = icon.tip.lines().next().filter(|_| vague) {
                app.name = line.to_owned();
            }
            found.push(Entry {
                app,
                running: true,
                icon: Some(icon),
            });
        }
        let mut add = |app: Option<AppIdentity>, running| {
            let Some(app) = app else { return };
            // An update may leave an older copy with the same name behind.
            if !found
                .iter()
                .any(|other| other.app.id == app.id || other.app.name == app.name)
            {
                found.push(Entry {
                    app,
                    running,
                    icon: None,
                });
            }
        };
        for (app, _) in self.running(&paths)? {
            add(Some(app), true);
        }
        for path in paths {
            // Store applications can only be started by an id that is not here.
            if !contains(&path, "\\windowsapps\\") && path.is_file() {
                add(self.resolver.resolve(None, Some(path)), false);
            }
        }
        found.sort_by_cached_key(|entry| (!entry.running, entry.app.name.to_lowercase()));
        Ok(found)
    }

    /// The registered programs that run, once for each of their processes.
    fn running(&mut self, paths: &[PathBuf]) -> Result<Vec<(AppIdentity, u32)>> {
        let names: HashSet<String> = paths.iter().filter_map(|path| file_name(path)).collect();
        let mut found = Vec::new();
        for process in processes(&names)? {
            let (Some(path), id) = process_details(process) else {
                continue;
            };
            if paths.iter().any(|other| same(other, &path)) {
                let app = self.resolver.resolve(id, Some(path));
                found.extend(app.map(|app| (app, process)));
            }
        }
        Ok(found)
    }

    /// Ends every process of a registered program.
    pub fn end(&mut self, id: &str) -> Result<()> {
        let _com = ComGuard::new();
        let mut result = Err(Error::UnknownApp);
        for (app, process) in self.running(&registered())? {
            if app.id == id {
                let ended = end_process(process);
                // The others often end by themselves with the first.
                if result.is_err() {
                    result = ended;
                }
            }
        }
        result
    }
}

/// Whether the program says less than the tip of its icon.
fn is_vague(path: &Path) -> bool {
    file_name(path).is_some_and(|name| name == "explorer.exe" || HOSTS.contains(&name.as_str()))
}

fn registered() -> Vec<PathBuf> {
    let ours = std::env::current_exe().unwrap_or_default();
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let mut folders = HashMap::new();
    let mut paths: Vec<PathBuf> = registry::subkeys(LIST)
        .into_iter()
        .filter_map(|key| registry::text(&format!("{LIST}\\{key}"), "ExecutablePath"))
        .filter_map(|path| expand(&path, &mut folders))
        // Parts of Windows have widgets of their own.
        .filter(|path| !path.starts_with(&windows) && file_name(path) != file_name(&ours))
        .filter(|path| file_name(path).is_some_and(|name| !HOSTS.contains(&name.as_str())))
        .collect();
    paths.sort();
    paths.dedup();
    paths
}

/// Paths may begin with the id of a known folder, such as Program Files.
fn expand(path: &str, folders: &mut HashMap<String, Option<String>>) -> Option<PathBuf> {
    let Some((id, rest)) = path.strip_prefix('{').and_then(|path| path.split_once('}')) else {
        return Some(path.into());
    };
    let folder = folders.entry(id.to_owned()).or_insert_with(|| {
        let id = GUID::try_from(id).ok()?;
        let path = unsafe { SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None) }.ok()?;
        take_string(path)
    });
    Some(format!("{}{rest}", folder.as_ref()?).into())
}

fn file_name(path: &Path) -> Option<String> {
    Some(path.file_name()?.to_string_lossy().to_lowercase())
}

fn same(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

fn contains(path: &Path, part: &str) -> bool {
    path.to_string_lossy().to_lowercase().contains(part)
}

/// Whether a program runs from exactly this file.
pub(super) fn is_running(path: &Path) -> bool {
    let names = file_name(path).into_iter().collect();
    processes(&names).is_ok_and(|found| {
        found.into_iter().any(|process| {
            process_details(process)
                .0
                .is_some_and(|other| same(&other, path))
        })
    })
}

/// The processes with one of these names, in lower case.
pub(super) fn processes(names: &HashSet<String>) -> Result<Vec<u32>> {
    let mut found = Vec::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?;
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let length = entry.szExeFile.iter().position(|&unit| unit == 0);
            let name = String::from_utf16_lossy(&entry.szExeFile[..length.unwrap_or(0)]);
            if names.contains(&name.to_lowercase()) {
                found.push(entry.th32ProcessID);
            }
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_folders_are_expanded() {
        let mut folders = HashMap::new();
        let path = expand(
            "{F38BF404-1D43-42F2-9305-67DE0B28FC23}\\explorer.exe",
            &mut folders,
        );
        assert!(path.unwrap().is_file());
        assert_eq!(
            expand("C:\\a.exe", &mut folders),
            Some(PathBuf::from("C:\\a.exe"))
        );
        assert_eq!(expand("{nonsense}\\a.exe", &mut folders), None);
    }

    #[test]
    fn lists_running_programs_first_and_only_once() {
        let mut finder = Finder::default();
        let apps = finder.find(Vec::new()).unwrap();
        for entry in &apps {
            println!("{} {}", entry.running, entry.app.name);
        }
        let start = std::time::Instant::now();
        finder.find(Vec::new()).unwrap();
        println!("again in {:?}", start.elapsed());
        assert!(apps.is_sorted_by_key(|entry| !entry.running));
        let ids: HashSet<_> = apps.iter().map(|entry| &entry.app.id).collect();
        assert_eq!(ids.len(), apps.len());
    }

    #[test]
    fn programs_that_only_host_others_are_named_by_their_icon() {
        let icon = |id: &str| LiveIcon {
            id: id.into(),
            picture: None,
            process: std::process::id(),
            tip: "First line\nSecond".into(),
        };
        let apps = Finder::default().find(vec![icon("a"), icon("b")]).unwrap();
        let live = apps.iter().filter(|entry| entry.icon.is_some());
        // This program has a name of its own, and both of its icons are kept.
        assert_eq!(
            live.filter(|entry| entry.app.name != "First line").count(),
            2
        );
        assert!(is_vague(Path::new("C:\\Windows\\Explorer.EXE")));
        assert!(!is_vague(Path::new("C:\\a\\Discord.exe")));
    }

    #[test]
    fn finds_running_programs_by_their_file() {
        let ours = std::env::current_exe().unwrap();
        assert!(is_running(&ours));
        assert!(!is_running(&ours.with_file_name("other.exe")));
        assert!(!is_running(
            &Path::new("C:\\elsewhere").join(ours.file_name().unwrap())
        ));
    }

    #[test]
    fn ends_only_programs_from_the_list() {
        let result = Finder::default().end("exe:c:\\no such program.exe");
        assert!(matches!(result, Err(Error::UnknownApp)));
    }
}
