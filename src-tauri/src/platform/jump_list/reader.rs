//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Finds the lists of an application, and lets the shell make sense of them. Only
//! for the helper process.

use std::{
    fs,
    mem::size_of,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use windows::{
    core::{Interface, GUID, HSTRING, PCSTR, PCWSTR, PWSTR},
    Win32::{
        Foundation::{ERROR_SUCCESS, PROPERTYKEY},
        Storage::{
            EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_Title},
            Packaging::Appx::{GetPackagePathByFullName, GetPackagesByPackageFamily},
        },
        System::Com::{
            CoCreateInstance, CoTaskMemFree, IPersistFile, IPersistStream, IStream,
            StructuredStorage::{
                IStorage, PropVariantToBoolean, PropVariantToStringAlloc, StgOpenStorage,
            },
            CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, STATFLAG_NONAME, STATSTG, STGM_READ,
            STGM_SHARE_DENY_WRITE, STGM_SHARE_EXCLUSIVE, STREAM_SEEK_CUR, STREAM_SEEK_SET,
        },
        UI::{
            Shell::{
                ApplicationActivationManager, ApplicationDocumentLists,
                Common::{IObjectArray, ITEMIDLIST},
                FOLDERID_LocalAppData, FOLDERID_ProgramFilesX64, FOLDERID_ProgramFilesX86,
                FOLDERID_RoamingAppData, FOLDERID_System, FOLDERID_SystemX86,
                FOLDERID_UserProgramFiles, FOLDERID_Windows, IApplicationActivationManager,
                IApplicationDocumentLists, IContextMenu, ILGetSize, IShellItem, IShellLinkW,
                PropertiesSystem::IPropertyStore,
                SHCreateItemFromIDList, SHCreateMemStream, SHGetIDListFromObject,
                SHGetKnownFolderPath, SHLoadIndirectString, ShellExecuteExW, ShellLink,
                ADLT_FREQUENT, ADLT_RECENT, AO_NONE, APPDOCLISTTYPE, CMF_DEFAULTONLY,
                CMINVOKECOMMANDINFO, KF_FLAG_DEFAULT, SEE_MASK_FLAG_NO_UI, SEE_MASK_INVOKEIDLIST,
                SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY,
            },
            WindowsAndMessaging::{
                AllowSetForegroundWindow, CreatePopupMenu, DestroyMenu, GetMenuDefaultItem,
                ASFW_ANY, GET_MENU_DEFAULT_ITEM_FLAGS, SW_SHOWNORMAL,
            },
        },
    },
};

use super::{
    super::{bin::expand, com::take_string, hwnd, identity},
    format::{self, Action, Category, Entry, Icon, Item, Known, Section},
};
use crate::applications::LaunchTarget;

/// A menu that is already open waits for this.
const BUDGET: Duration = Duration::from_millis(900);
/// Looking for the shortcut of a program is given up after this many.
const MOST_SHORTCUTS: usize = 400;
/// Enough to have some left after those that are not worth showing.
const SPARE: usize = format::MOST_KNOWN * 2;

const DESTINATIONS: u128 = 0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3;
const IS_SEPARATOR: PROPERTYKEY = key(DESTINATIONS, 6);
const CONTEXT: PROPERTYKEY = key(DESTINATIONS, 20);
const LOGO: PROPERTYKEY = key(DESTINATIONS, 29);
const ARGUMENTS: PROPERTYKEY = key(0x436f2667_14e2_4feb_b30a_146c53b5b674, 100);

const fn key(family: u128, id: u32) -> PROPERTYKEY {
    PROPERTYKEY {
        fmtid: GUID::from_u128(family),
        pid: id,
    }
}

/// Stops starting new things once time is up.
#[derive(Clone, Copy)]
struct Deadline(Instant);

impl Deadline {
    fn is_over(self) -> bool {
        Instant::now() >= self.0
    }
}

pub fn read(target: &LaunchTarget, window: Option<i64>) -> Vec<Section> {
    let deadline = Deadline(Instant::now() + BUDGET);
    let Some(lists) = Lists::new() else {
        return Vec::new();
    };
    let ids = ids(target, window);
    let found = ids.iter().find(|id| lists.has(id)).cloned().or_else(|| {
        let LaunchTarget::Executable(program) = target else {
            return None;
        };
        // Programs such as browsers have an id that only their shortcut knows.
        let id = id_of_shortcut(program, deadline)?;
        lists.has(&id).then_some(id)
    });
    match found.or_else(|| ids.into_iter().next()) {
        Some(id) => lists.read(&id, deadline),
        None => Vec::new(),
    }
}

/// What the lists of an application may be kept under, best guess first.
fn ids(target: &LaunchTarget, window: Option<i64>) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    let mut add = |id: String| {
        if !id.is_empty() && !ids.iter().any(|other| other.eq_ignore_ascii_case(&id)) {
            ids.push(id);
        }
    };
    if let Some(id) = window.and_then(|window| identity::window_model_id(hwnd(window))) {
        format::with_shorter_ids(&id).into_iter().for_each(&mut add);
    }
    match target {
        LaunchTarget::AppUserModelId(id) => {
            format::with_shorter_ids(id).into_iter().for_each(&mut add);
        }
        LaunchTarget::Executable(path) => {
            let path = path.to_string_lossy();
            format::with_known_folder(&path, &known_folders())
                .into_iter()
                .for_each(&mut add);
            add(path.into_owned());
        }
    }
    ids
}

fn known_folders() -> Vec<(String, &'static str)> {
    [
        (FOLDERID_System, "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}"),
        (FOLDERID_SystemX86, "{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}"),
        (FOLDERID_Windows, "{F38BF404-1D43-42F2-9305-67DE0B28FC23}"),
        (
            FOLDERID_ProgramFilesX64,
            "{6D809377-6AF0-444B-8957-A3773F02200E}",
        ),
        (
            FOLDERID_ProgramFilesX86,
            "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}",
        ),
        (
            FOLDERID_UserProgramFiles,
            "{5CD7AEE2-2219-4A67-B85D-6C9CE15660CB}",
        ),
        (
            FOLDERID_LocalAppData,
            "{F1B32785-6FBA-4FCF-9D55-7B8E7F157091}",
        ),
        (
            FOLDERID_RoamingAppData,
            "{3EB685DB-65F9-4CF6-A03A-E3EF65729F3D}",
        ),
    ]
    .into_iter()
    .filter_map(|(folder, id)| {
        let path = unsafe { SHGetKnownFolderPath(&folder, KF_FLAG_DEFAULT, None) }.ok()?;
        Some((take_string(path)?, id))
    })
    .collect()
}

/// Looks through the Start menu for the shortcut to a program.
fn id_of_shortcut(program: &Path, deadline: Deadline) -> Option<String> {
    let menu = "Microsoft\\Windows\\Start Menu\\Programs";
    let mut folders: Vec<PathBuf> = ["APPDATA", "ProgramData"]
        .iter()
        .filter_map(|name| Some(PathBuf::from(std::env::var_os(name)?).join(menu)))
        .collect();
    let mut looked = 0;
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            if looked >= MOST_SHORTCUTS || deadline.is_over() {
                return None;
            }
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                folders.push(path);
            } else if path
                .extension()
                .is_some_and(|kind| kind.eq_ignore_ascii_case("lnk"))
            {
                looked += 1;
                let id = shortcut(&path).filter(|(leads_to, _)| {
                    leads_to
                        .as_os_str()
                        .eq_ignore_ascii_case(program.as_os_str())
                });
                if let Some((_, id)) = id {
                    return Some(id);
                }
            }
        }
    }
    None
}

/// Where a shortcut leads, and the id it gives to it.
fn shortcut(path: &Path) -> Option<(PathBuf, String)> {
    let link = new_link()?;
    let file: IPersistFile = link.cast().ok()?;
    unsafe { file.Load(&HSTRING::from(path), STGM_READ) }.ok()?;
    let properties = Properties::of(&link);
    Some((
        path_of(&link)?.into(),
        properties.text(&PKEY_AppUserModel_ID)?,
    ))
}

fn new_link() -> Option<IShellLinkW> {
    unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }.ok()
}

/// Reads a shortcut from the beginning of `bytes`, and says how long it was.
fn link_from(bytes: &[u8]) -> Option<(IShellLinkW, usize)> {
    let link = new_link()?;
    unsafe {
        let stream = SHCreateMemStream(Some(bytes))?;
        link.cast::<IPersistStream>().ok()?.Load(&stream).ok()?;
        let mut read = 0;
        stream.Seek(0, STREAM_SEEK_CUR, Some(&mut read)).ok()?;
        let read = usize::try_from(read).ok()?;
        (read > 0 && read <= bytes.len()).then_some((link, read))
    }
}

/// The folders Windows keeps jump lists in.
struct Lists {
    custom: PathBuf,
    automatic: PathBuf,
}

impl Lists {
    fn new() -> Option<Self> {
        let recent = PathBuf::from(std::env::var_os("APPDATA")?).join("Microsoft\\Windows\\Recent");
        Some(Self {
            custom: recent.join("CustomDestinations"),
            automatic: recent.join("AutomaticDestinations"),
        })
    }

    fn files(&self, name: &str) -> [PathBuf; 2] {
        [
            self.custom.join(format!("{name}.customDestinations-ms")),
            self.automatic
                .join(format!("{name}.automaticDestinations-ms")),
        ]
    }

    fn has(&self, id: &str) -> bool {
        self.files(&format::file_name(id))
            .iter()
            .any(|file| file.is_file())
    }

    fn read(&self, id: &str, deadline: Deadline) -> Vec<Section> {
        let [custom, automatic] = self.files(&format::file_name(id));
        let own = own_list(&custom, deadline);
        let wants = |category: &Category<Item>| {
            own.as_ref()
                .is_some_and(|own| own.iter().any(|other| other == category))
        };
        let (wants_recent, wants_frequent) = (
            own.is_none() || wants(&Category::Recent),
            wants(&Category::Frequent),
        );
        let ask = |wanted: bool, kind| {
            if wanted && !deadline.is_over() {
                documents(id, kind, deadline)
            } else {
                Vec::new()
            }
        };
        let recent = ask(wants_recent, ADLT_RECENT);
        let frequent = ask(wants_frequent, ADLT_FREQUENT);
        let kept = kept_list(
            &automatic,
            wants_recent && recent.is_empty(),
            wants_frequent && frequent.is_empty(),
            deadline,
        )
        .unwrap_or_default();
        let either = |first: Vec<Item>, second| if first.is_empty() { second } else { first };
        let known = Known {
            pinned: kept.pinned,
            recent: either(recent, kept.recent),
            frequent: either(frequent, kept.frequent),
        };
        format::arrange(own, known)
    }
}

fn is_small(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|file| file.is_file() && file.len() <= format::LARGEST as u64)
}

/// What the application put together. `None` when it did not.
fn own_list(path: &Path, deadline: Deadline) -> Option<Vec<Category<Item>>> {
    if !is_small(path) {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let mut list = format::custom(&bytes, |bytes| {
        if deadline.is_over() {
            return None;
        }
        let (link, length) = link_from(bytes)?;
        Some((describe(&link, None, &bytes[..length]), length))
    });
    for category in &mut list {
        if let Category::Named(title, _) = category {
            *title = in_words(title);
        }
    }
    Some(list)
}

/// Asks Windows for recent or frequent files.
fn documents(id: &str, kind: APPDOCLISTTYPE, deadline: Deadline) -> Vec<Item> {
    let list = || -> windows::core::Result<IObjectArray> {
        unsafe {
            let lists: IApplicationDocumentLists =
                CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)?;
            lists.SetAppID(&HSTRING::from(id))?;
            lists.GetList(kind, SPARE as u32)
        }
    };
    let Ok(list) = list() else {
        return Vec::new();
    };
    let count = unsafe { list.GetCount() }.unwrap_or(0).min(SPARE as u32);
    (0..count)
        .take_while(|_| !deadline.is_over())
        .filter_map(|index| {
            if let Ok(item) = unsafe { list.GetAt::<IShellItem>(index) } {
                return describe_place(&item);
            }
            let link: IShellLinkW = unsafe { list.GetAt(index) }.ok()?;
            describe(&link, None, &written(&link)?)
        })
        .collect()
}

/// What Windows noted down for the application itself, where the pins are.
fn kept_list(path: &Path, recent: bool, frequent: bool, deadline: Deadline) -> Option<Known> {
    if !is_small(path) || deadline.is_over() {
        return None;
    }
    let inside = STGM_READ | STGM_SHARE_EXCLUSIVE;
    unsafe {
        let access = STGM_READ | STGM_SHARE_DENY_WRITE;
        let file: IStorage = StgOpenStorage(&HSTRING::from(path), None, access, None, 0).ok()?;
        let open = |name: &str| {
            let stream = file
                .OpenStream(&HSTRING::from(name), None, inside, 0)
                .ok()?;
            contents(&stream)
        };
        let entries = format::entries(&open("DestList")?);
        let load = |list: Vec<&Entry>, most: usize| -> Vec<Item> {
            list.into_iter()
                .take_while(|_| !deadline.is_over())
                .filter_map(|entry| {
                    let bytes = open(&format!("{:x}", entry.id))?;
                    let (link, _) = link_from(&bytes)?;
                    describe(&link, Some(&entry.path), &bytes)
                })
                .take(most)
                .collect()
        };
        let only = |wanted: bool, list| {
            if wanted {
                load(list, SPARE)
            } else {
                Vec::new()
            }
        };
        Some(Known {
            pinned: load(format::pinned(&entries), format::MOST_PINNED),
            recent: only(recent, format::recent(&entries)),
            frequent: only(frequent, format::frequent(&entries)),
        })
    }
}

/// Everything in a stream that is not too long.
unsafe fn contents(stream: &IStream) -> Option<Vec<u8>> {
    let mut about = STATSTG::default();
    stream.Stat(&mut about, STATFLAG_NONAME).ok()?;
    let size = usize::try_from(about.cbSize).ok()?;
    if size > format::LARGEST {
        return None;
    }
    let mut bytes = vec![0; size];
    let mut read = 0;
    stream
        .Read(bytes.as_mut_ptr().cast(), size as u32, Some(&mut read))
        .ok()
        .ok()?;
    bytes.truncate(read as usize);
    Some(bytes)
}

fn written(link: &IShellLinkW) -> Option<Vec<u8>> {
    unsafe {
        let stream = SHCreateMemStream(None)?;
        let link: IPersistStream = link.cast().ok()?;
        link.Save(&stream, false).ok()?;
        stream.Seek(0, STREAM_SEEK_SET, None).ok()?;
        contents(&stream)
    }
}

struct Properties(Option<IPropertyStore>);

impl Properties {
    fn of(link: &IShellLinkW) -> Self {
        Self(link.cast().ok())
    }

    fn text(&self, key: &PROPERTYKEY) -> Option<String> {
        unsafe {
            let value = self.0.as_ref()?.GetValue(key).ok()?;
            PropVariantToStringAlloc(&value).ok().and_then(take_string)
        }
    }

    fn is_set(&self, key: &PROPERTYKEY) -> bool {
        let value = || unsafe {
            let value = self.0.as_ref()?.GetValue(key).ok()?;
            PropVariantToBoolean(&value).ok()
        };
        value().is_some_and(|set| set.as_bool())
    }
}

/// A text that one of the functions of a shortcut writes.
fn text_of(get: impl FnOnce(&mut [u16]) -> windows::core::Result<()>) -> Option<String> {
    let mut text = [0u16; 2048];
    get(&mut text).ok()?;
    until_zero(&text)
}

fn until_zero(text: &[u16]) -> Option<String> {
    let length = text
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(text.len());
    (length > 0).then(|| String::from_utf16_lossy(&text[..length]))
}

fn path_of(link: &IShellLinkW) -> Option<String> {
    text_of(|text| unsafe { link.GetPath(text, std::ptr::null_mut(), 0) })
}

/// Makes an entry of a shortcut. `bytes` is what it was read from, and `path` is
/// what the list says it leads to. `None` for lines between others, and for those
/// without a name people can read.
fn describe(link: &IShellLinkW, path: Option<&str>, bytes: &[u8]) -> Option<Item> {
    let properties = Properties::of(link);
    if properties.is_set(&IS_SEPARATOR) {
        return None;
    }
    // Only Store applications have one with this sign, and no path.
    let app = properties
        .text(&PKEY_AppUserModel_ID)
        .filter(|id| id.contains('!'));
    let leads_to = path_of(link).filter(|_| app.is_none());
    let arguments = text_of(|text| unsafe { link.GetArguments(text) });
    let about = text_of(|text| unsafe { link.GetDescription(text) });
    let mut index = 0;
    let location = text_of(|text| unsafe { link.GetIconLocation(text, &mut index) })
        .map(|file| (PathBuf::from(expand(&file)), index));
    let logo = app.as_ref().filter(|_| location.is_none()).and_then(|app| {
        let logo = properties.text(&LOGO)?;
        Some((logo_file(&logo, app)?, 0))
    });

    let place = app.is_none().then(|| place_of(link)).flatten();
    let name = [
        properties.text(&PKEY_Title),
        about,
        place.as_ref().and_then(|place| name_of(place)),
        path.map(str::to_owned),
        leads_to.clone(),
    ]
    .into_iter()
    .flatten()
    .find_map(|name| format::readable(&in_words(&name)))?;

    let action = match app {
        Some(app) => Action::Task {
            app,
            arguments: arguments
                .clone()
                .or_else(|| properties.text(&CONTEXT))
                .or_else(|| properties.text(&ARGUMENTS))
                .unwrap_or_default(),
        },
        None => Action::Link(bytes.to_vec()),
    };
    let leads_to = leads_to.map(PathBuf::from);
    Some(Item {
        name,
        icon: Icon::choose(location.or(logo), leads_to.clone()),
        // A program with something to do is not a file to open.
        file: leads_to.filter(|_| arguments.is_none()),
        action,
    })
}

fn describe_place(item: &IShellItem) -> Option<Item> {
    let name = unsafe { item.GetDisplayName(SIGDN_NORMALDISPLAY) };
    let name = format::readable(&take_string(name.ok()?)?)?;
    let place = unsafe {
        let place = SHGetIDListFromObject(item).ok()?;
        let bytes = copy_place(place);
        CoTaskMemFree(Some(place.cast()));
        bytes?
    };
    let file = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) };
    let file = file.ok().and_then(take_string).map(PathBuf::from);
    Some(Item {
        name,
        icon: Icon::choose(None, file.clone()),
        file,
        action: Action::Place(place),
    })
}

fn place_of(link: &IShellLinkW) -> Option<Vec<u8>> {
    unsafe {
        let place = link.GetIDList().ok().filter(|place| !place.is_null())?;
        let bytes = copy_place(place);
        CoTaskMemFree(Some(place.cast()));
        bytes
    }
}

unsafe fn copy_place(place: *const ITEMIDLIST) -> Option<Vec<u8>> {
    const LONGEST: usize = 64 * 1024;
    let size = ILGetSize(Some(place)) as usize;
    (size > 2 && size <= LONGEST)
        .then(|| std::slice::from_raw_parts(place.cast::<u8>(), size).to_vec())
}

/// Copies it to where the shell may read it: it has to start at an even address
/// and end with a zero.
fn aligned(place: &[u8]) -> Vec<u16> {
    place
        .chunks(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair.get(1).copied().unwrap_or(0)]))
        .chain([0, 0])
        .collect()
}

fn name_of(place: &[u8]) -> Option<String> {
    let place = aligned(place);
    unsafe {
        let item: IShellItem = SHCreateItemFromIDList(place.as_ptr().cast()).ok()?;
        take_string(item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?)
    }
}

/// Looks up a text such as `@file.dll,-5` in the user's language.
fn in_words(text: &str) -> String {
    let text = text.trim();
    let mut found = [0u16; 512];
    if text.starts_with('@')
        && unsafe { SHLoadIndirectString(&HSTRING::from(text), &mut found, None) }.is_ok()
    {
        if let Some(found) = until_zero(&found) {
            return found;
        }
    }
    text.to_owned()
}

/// The picture of a Store application's task, in whichever size there is.
fn logo_file(address: &str, app: &str) -> Option<PathBuf> {
    let (family, _) = app.split_once('!')?;
    let file = if let Some(file) = format::package_file(address, "ms-appx") {
        package_folder(family)?.join(file)
    } else {
        let rest = address.strip_prefix("ms-appdata:///")?;
        let (kind, _) = rest.split_once('/')?;
        let folder = match kind {
            "local" => "LocalState",
            "roaming" => "RoamingState",
            "temp" => "TempState",
            _ => return None,
        };
        let file = format::package_file(&format!("ms-appdata://{rest}"), "ms-appdata")?;
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("Packages")
            .join(family)
            .join(folder)
            .join(file)
    };
    let (stem, kind) = (file.file_stem()?.to_str()?, file.extension()?.to_str()?);
    let sized = ["scale-200", "scale-150", "scale-100", "targetsize-32"]
        .map(|size| file.with_file_name(format!("{stem}.{size}.{kind}")));
    [file.clone()]
        .into_iter()
        .chain(sized)
        .find(|file| file.is_file())
}

fn package_folder(family: &str) -> Option<PathBuf> {
    let family = HSTRING::from(family);
    let (mut count, mut length) = (0, 0);
    unsafe {
        let _ = GetPackagesByPackageFamily(&family, &mut count, None, &mut length, None);
        if count == 0 || length == 0 {
            return None;
        }
        let mut names = vec![PWSTR::null(); count as usize];
        let mut text = vec![0u16; length as usize];
        let found = GetPackagesByPackageFamily(
            &family,
            &mut count,
            Some(names.as_mut_ptr()),
            &mut length,
            Some(PWSTR(text.as_mut_ptr())),
        );
        let name = names.first().filter(|name| !name.is_null())?;
        if found != ERROR_SUCCESS {
            return None;
        }
        let name = PCWSTR(name.0);
        let mut length = 0;
        let _ = GetPackagePathByFullName(name, &mut length, None);
        let mut path = vec![0u16; length as usize];
        let found = GetPackagePathByFullName(name, &mut length, Some(PWSTR(path.as_mut_ptr())));
        (found == ERROR_SUCCESS).then(|| until_zero(&path).map(PathBuf::from))?
    }
}

/// Returns whether that worked.
pub fn open(action: &Action) -> bool {
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let opened = match action {
            Action::Link(link) => open_link(link),
            Action::Place(place) => open_place(place),
            Action::Task { app, arguments } => open_task(app, arguments),
        };
        opened.is_some()
    }
}

unsafe fn open_task(app: &str, arguments: &str) -> Option<()> {
    let manager: IApplicationActivationManager =
        CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER).ok()?;
    let (app, arguments) = (HSTRING::from(app), HSTRING::from(arguments));
    manager
        .ActivateApplication(&app, &arguments, AO_NONE)
        .ok()
        .map(drop)
}

unsafe fn open_place(place: &[u8]) -> Option<()> {
    let mut place = aligned(place);
    ShellExecuteExW(&mut SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_INVOKEIDLIST | SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
        lpIDList: place.as_mut_ptr().cast(),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    })
    .ok()
}

/// Chooses what a double-click on the shortcut would.
unsafe fn open_link(link: &[u8]) -> Option<()> {
    let menu: IContextMenu = link_from(link)?.0.cast().ok()?;
    let entries = CreatePopupMenu().ok()?;
    let filled = menu.QueryContextMenu(entries, 0, 1, 0x7fff, CMF_DEFAULTONLY);
    let usual = GetMenuDefaultItem(entries, 0, GET_MENU_DEFAULT_ITEM_FLAGS(0));
    let chosen = if usual == u32::MAX { 1 } else { usual.max(1) };
    let opened = filled.ok().and_then(|()| {
        menu.InvokeCommand(&CMINVOKECOMMANDINFO {
            cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
            fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
            lpVerb: PCSTR((chosen as usize - 1) as *const u8),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        })
    });
    let _ = DestroyMenu(entries);
    opened.ok()
}

/// Reads every list there is. Returns how many there are, how many entries they
/// have, and how many of those have a name that is not one.
#[cfg(test)]
pub fn audit() -> (usize, usize, usize) {
    let lists = Lists::new().unwrap();
    let deadline = Deadline(Instant::now() + Duration::from_secs(60));
    let (mut count, mut items, mut odd) = (0, 0, 0);
    let mut look = |sections: Vec<Section>| {
        count += 1;
        for item in sections.into_iter().flat_map(|section| section.items) {
            items += 1;
            odd += usize::from(format::readable(&item.name).as_ref() != Some(&item.name));
        }
    };
    for file in fs::read_dir(&lists.custom).unwrap().flatten() {
        let own = own_list(&file.path(), deadline);
        look(format::arrange(own, Known::default()));
    }
    for file in fs::read_dir(&lists.automatic).unwrap().flatten() {
        let kept = kept_list(&file.path(), true, true, deadline);
        look(format::arrange(None, kept.unwrap_or_default()));
    }
    (count, items, odd)
}
