//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Finds files by name in Windows' own search index.

use std::{
    env,
    ffi::c_void,
    mem::offset_of,
    path::{Path, PathBuf},
    sync::{mpsc, Mutex, PoisonError},
    thread,
    time::{Duration, Instant},
};

use windows::{
    core::{w, IUnknown, Interface, Result, GUID, HSTRING},
    Win32::System::{
        Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER},
        Search::{
            IAccessor, ICommandText, IDBCreateCommand, IDBCreateSession, IDBInitialize,
            IDataInitialize, IRowset, DBACCESSOR_ROWDATA, DBBINDING, DBMEMOWNER_CLIENTOWNED,
            DBPART_STATUS, DBPART_VALUE, DBSTATUS_S_OK, DBTYPE_WSTR, DB_S_ENDOFROWSET, HACCESSOR,
            MSDAINITIALIZE,
        },
    },
};

use super::com::ComGuard;

/// Rows looked through at most, and files kept.
/// Where programs are built, thousands of files match before one of the user's.
const ROWS: usize = 6000;
const KEEP: usize = 60;
const BATCH: usize = 200;
/// For one question; what was found by then is good enough.
const LONG_ENOUGH: Duration = Duration::from_millis(900);
/// Nobody searches for more than this.
const LONGEST: usize = 100;
const PATH_UNITS: usize = 1024;
/// The connection is closed after nothing was asked for this long.
const IDLE: Duration = Duration::from_secs(60);
const PATIENCE: Duration = Duration::from_secs(5);
/// `DBGUID_DEFAULT`: the provider's own language.
const DEFAULT_DIALECT: GUID = GUID::from_u128(0xc8b521fb_5cf3_11ce_ade5_00aa0044773d);

struct Question {
    words: String,
    answer: mpsc::Sender<Vec<PathBuf>>,
}

static ASK: Mutex<Option<mpsc::Sender<Question>>> = Mutex::new(None);

/// Files with names like this, those changed last first. Blocks. Of questions
/// asked while another is being answered, only the last one gets an answer.
pub fn find(query: &str) -> Vec<PathBuf> {
    let Some(words) = wanted(query) else {
        return Vec::new();
    };
    let (answer, found) = mpsc::channel();
    {
        let mut ask = ASK.lock().unwrap_or_else(PoisonError::into_inner);
        let question = Question { words, answer };
        // The thread ends by itself when nobody searches.
        let refused = match ask.as_ref() {
            Some(ask) => ask.send(question).err().map(|error| error.0),
            None => Some(question),
        };
        if let Some(question) = refused {
            let (sender, questions) = mpsc::channel();
            let _ = sender.send(question);
            thread::spawn(move || answer_all(&questions));
            *ask = Some(sender);
        }
    }
    found.recv_timeout(PATIENCE).unwrap_or_default()
}

fn answer_all(questions: &mpsc::Receiver<Question>) {
    let _com = ComGuard::multithreaded();
    let mut index = None;
    while let Ok(first) = questions.recv_timeout(IDLE) {
        let last = questions.try_iter().last().unwrap_or(first);
        let found = look(&mut index, &last.words)
            .inspect_err(|error| log::warn!("The search index did not answer: {error}"));
        let _ = last.answer.send(found.unwrap_or_default());
    }
}

/// Connects again when the search service was restarted.
fn look(index: &mut Option<Index>, words: &str) -> Result<Vec<PathBuf>> {
    if let Some(Ok(found)) = index.as_ref().map(|index| index.find(words)) {
        return Ok(found);
    }
    *index = None;
    let fresh = Index::open()?;
    let found = fresh.find(words)?;
    *index = Some(fresh);
    Ok(found)
}

/// The folders people keep their own things in.
fn own_folders() -> Vec<String> {
    let mut folders = Vec::new();
    if let Some(home) = env::var_os("USERPROFILE") {
        let names = [
            "Desktop",
            "Documents",
            "Downloads",
            "Music",
            "Pictures",
            "Videos",
        ];
        folders.extend(names.map(|name| Path::new(&home).join(name)));
    }
    folders.extend(env::var_os("OneDrive").map(PathBuf::from));
    folders
        .iter()
        .map(|folder| folder.to_string_lossy().replace('\\', "/"))
        .collect()
}

fn question(folders: &[String], words: &str) -> String {
    let scopes: Vec<_> = folders
        .iter()
        .map(|folder| format!("SCOPE='file:{}'", folder.replace('\'', "''")))
        .collect();
    format!(
        "SELECT TOP {ROWS} System.ItemUrl FROM SystemIndex WHERE ({}) \
         AND CONTAINS(System.FileName,'{words}') ORDER BY System.DateModified DESC",
        scopes.join(" OR ")
    )
}

/// Signs inside words that are not letters by themselves: accents, and what
/// joins consonants in Hindi, Bengali, Thai and others.
fn joins(character: char) -> bool {
    let code = u32::from(character);
    match code {
        0x0300..=0x036F | 0x0E47..=0x0E4E | 0x1039..=0x103A | 0x17D2 | 0x200C..=0x200D => true,
        // Every Indian script has them at the same place in its block.
        0x0900..=0x0DFF => matches!(code & 0x7F, 0x3C | 0x4D),
        _ => false,
    }
}

/// Only letters and digits, so nothing that is typed can change the question.
/// `None` when that is too little to ask for.
fn wanted(query: &str) -> Option<String> {
    let query: String = query.chars().take(LONGEST).collect();
    let words: Vec<String> = query
        .split(|c: char| !c.is_alphanumeric() && !joins(c))
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    if words.iter().map(|word| word.chars().count()).max()? < 2 {
        return None;
    }
    let all: Vec<_> = words.iter().map(|word| format!("\"{word}*\"")).collect();
    Some(all.join(" AND "))
}

/// The address keeps the real names of folders, where the path for display has
/// translated ones that cannot be opened.
fn path_of(address: &str) -> Option<String> {
    let scheme = address.get(..5)?;
    if !scheme.eq_ignore_ascii_case("file:") {
        return None;
    }
    let path = address[5..].replace('/', "\\");
    let start = path.as_bytes();
    (start.len() > 3 && start[0].is_ascii_alphabetic() && start[1] == b':' && start[2] == b'\\')
        .then_some(path)
}

/// Programs keep folders full of files that nobody looks for.
fn is_worth_listing(path: &str) -> bool {
    const SKIP: [&str; 8] = [
        "node_modules",
        "appdata",
        "__pycache__",
        "site-packages",
        "$recycle.bin",
        "winsxs",
        "programdata",
        "target",
    ];
    let (folder, name) = path.rsplit_once('\\').unwrap_or_default();
    !name.is_empty()
        && !name.starts_with(['.', '~'])
        && !folder.split('\\').any(|part| {
            part.starts_with('.') || SKIP.iter().any(|skip| part.eq_ignore_ascii_case(skip))
        })
}

/// One row as the index fills it in.
#[repr(C)]
struct Row {
    status: u32,
    path: [u16; PATH_UNITS],
}

struct Index(IDBCreateCommand);

impl Index {
    fn open() -> Result<Self> {
        unsafe {
            let connect: IDataInitialize =
                CoCreateInstance(&MSDAINITIALIZE, None, CLSCTX_INPROC_SERVER)?;
            let mut source: Option<IUnknown> = None;
            connect.GetDataSource(
                None,
                CLSCTX_INPROC_SERVER.0,
                w!("provider=Search.CollatorDSO.1;EXTENDED PROPERTIES=\"Application=Windows\""),
                &IDBInitialize::IID,
                &mut source,
            )?;
            let source: IDBInitialize = source.ok_or_else(windows::core::Error::empty)?.cast()?;
            source.Initialize()?;
            let session = source
                .cast::<IDBCreateSession>()?
                .CreateSession(None, &IDBCreateCommand::IID)?;
            Ok(Self(session.cast()?))
        }
    }

    /// Those in the user's own folders first.
    fn find(&self, words: &str) -> Result<Vec<PathBuf>> {
        let own = own_folders();
        let mut found = if own.is_empty() {
            Vec::new()
        } else {
            self.paths(&question(&own, words))?
        };
        if found.len() < KEEP {
            for path in self.paths(&question(&[String::new()], words))? {
                if !found.contains(&path) {
                    found.push(path);
                }
            }
            found.truncate(KEEP);
        }
        Ok(found)
    }

    fn paths(&self, sql: &str) -> Result<Vec<PathBuf>> {
        unsafe {
            let command: ICommandText = self.0.CreateCommand(None, &ICommandText::IID)?.cast()?;
            command.SetCommandText(&DEFAULT_DIALECT, &HSTRING::from(sql))?;
            let mut rows: Option<IUnknown> = None;
            command.Execute(None, &IRowset::IID, None, None, Some(&mut rows))?;
            let Some(rows) = rows else {
                return Ok(Vec::new());
            };
            let rows: IRowset = rows.cast()?;
            let accessor: IAccessor = rows.cast()?;
            let binding = DBBINDING {
                iOrdinal: 1,
                obStatus: offset_of!(Row, status),
                obValue: offset_of!(Row, path),
                dwPart: (DBPART_VALUE.0 | DBPART_STATUS.0) as u32,
                dwMemOwner: DBMEMOWNER_CLIENTOWNED.0 as u32,
                cbMaxLen: PATH_UNITS * 2,
                wType: DBTYPE_WSTR.0 as u16,
                ..Default::default()
            };
            let mut handle = HACCESSOR::default();
            accessor.CreateAccessor(
                DBACCESSOR_ROWDATA.0 as u32,
                1,
                &binding,
                size_of::<Row>(),
                &mut handle,
                None,
            )?;
            let found = read_rows(&rows, handle);
            let _ = accessor.ReleaseAccessor(handle, None);
            found
        }
    }
}

unsafe fn read_rows(rows: &IRowset, accessor: HACCESSOR) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut row = Box::new(Row {
        status: 0,
        path: [0; PATH_UNITS],
    });
    let started = Instant::now();
    while found.len() < KEEP && started.elapsed() < LONG_ENOUGH {
        let (mut count, mut handles) = (0usize, std::ptr::null_mut::<usize>());
        // The safe wrapper hides the difference between "ok" and "that was all".
        let status = (Interface::vtable(rows).GetNextRows)(
            Interface::as_raw(rows),
            0,
            0,
            BATCH as isize,
            &mut count,
            &mut handles,
        );
        status.ok()?;
        if count > 0 && !handles.is_null() {
            // SAFETY: the provider has just put that many handles there.
            for handle in std::slice::from_raw_parts(handles, count) {
                let read = rows.GetData(*handle, accessor, (&raw mut *row).cast::<c_void>());
                if read.is_err() || row.status != DBSTATUS_S_OK.0 as u32 {
                    continue;
                }
                let end = row.path.iter().position(|unit| *unit == 0);
                let address = String::from_utf16_lossy(&row.path[..end.unwrap_or(PATH_UNITS)]);
                let path = path_of(&address).filter(|path| is_worth_listing(path));
                found.extend(path.map(PathBuf::from));
            }
            let _ = rows.ReleaseRows(
                count,
                handles,
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            CoTaskMemFree(Some(handles.cast()));
        }
        if count == 0 || status == DB_S_ENDOFROWSET {
            break;
        }
    }
    found.truncate(KEEP);
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_typed_cannot_change_the_question() {
        assert_eq!(
            wanted("o'neil \"x\" report%").as_deref(),
            Some("\"o*\" AND \"neil*\" AND \"x*\" AND \"report*\"")
        );
        assert!(!wanted("aa' OR 1=1 --").unwrap().contains(['\'', '=']));
        let long = "word ".repeat(200);
        assert_eq!(wanted(&long), wanted(&long[..LONGEST]));
        let asked = question(&["C:/Users/o'neil".into(), "D:/b".into()], "\"a*\"");
        assert!(asked.contains("(SCOPE='file:C:/Users/o''neil' OR SCOPE='file:D:/b')"));
    }

    #[test]
    fn asks_only_when_there_is_something_to_look_for() {
        assert_eq!(wanted("a"), None);
        assert_eq!(wanted("  '' "), None);
        assert_eq!(wanted("re").as_deref(), Some("\"re*\""));
        assert_eq!(wanted("हिन्दी").as_deref(), Some("\"हिन्दी*\""));
    }

    #[test]
    fn an_address_becomes_the_path_to_open() {
        assert_eq!(
            path_of("FILE:D:/a b/#1 100% ü.txt").as_deref(),
            Some("D:\\a b\\#1 100% ü.txt")
        );
        for other in [
            "file://server/a.txt",
            "mapi://x",
            "file:",
            "C:/a.txt",
            "fıle:C:/a",
            "",
        ] {
            assert_eq!(path_of(other), None, "{other}");
        }
    }

    #[test]
    fn leaves_out_what_programs_keep_for_themselves() {
        assert!(is_worth_listing("D:\\work\\report.docx"));
        for path in [
            "D:\\x\\node_modules\\a\\readme.md",
            "C:\\Users\\me\\AppData\\Local\\a.txt",
            "D:\\x\\.git\\config",
            "D:\\x\\~$report.docx",
        ] {
            assert!(!is_worth_listing(path), "{path}");
        }
    }

    #[test]
    #[ignore = "asks the search index of this computer, and prints only numbers"]
    fn the_index_answers() {
        for query in ["re", "read", "pic"] {
            let started = std::time::Instant::now();
            println!("{} files in {:?}", find(query).len(), started.elapsed());
        }
    }
}
