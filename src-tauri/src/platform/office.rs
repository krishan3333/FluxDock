//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Turns documents, spreadsheets and presentations into other formats with the
//! Microsoft Office on this computer. It works unseen, on a copy, and runs no
//! macros. An Office the user is working in is left alone.

use std::{
    mem::ManuallyDrop,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use windows::{
    core::{Error as NativeError, Result, BOOL, BSTR, GUID, HRESULT, HSTRING, PCWSTR},
    Win32::{
        Foundation::{
            CloseHandle, DISP_E_PARAMNOTFOUND, HWND, LPARAM, RPC_E_CALL_REJECTED,
            RPC_E_SERVERCALL_RETRYLATER,
        },
        System::{
            Com::{
                CLSIDFromProgID, CoCreateInstance, IDispatch, CLSCTX_LOCAL_SERVER, DISPATCH_FLAGS,
                DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS, EXCEPINFO,
            },
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
                TH32CS_SNAPPROCESS,
            },
            Ole::DISPID_PROPERTYPUT,
            Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE},
            Variant::{VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_ERROR},
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GetClassNameW, GetWindowThreadProcessId, IsWindowVisible,
        },
    },
};

use super::{actions::end_process, com::ComGuard};
use crate::tools::{Kind, Made, To};

/// A busy Office is asked again this often.
const AGAIN: Duration = Duration::from_millis(100);
const PATIENCE: Duration = Duration::from_secs(60);
/// Just long enough to tidy up once it should stop.
const HURRY: Duration = Duration::from_secs(2);
/// Excel's own word for being busy.
const EXCEL_BUSY: HRESULT = HRESULT(0x800A_C472_u32 as i32);
/// An Office that was told to quit is gone by then.
const LEAVING: Duration = Duration::from_secs(5);
/// Never a real one. A locked file is then refused instead of asked about.
const NO_PASSWORD: &str = "\u{1}none";

const MACROS_OFF: i32 = 3;
const UTF8: i32 = 65001;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Program {
    Word,
    Excel,
    PowerPoint,
}

impl Program {
    fn of(kind: Kind) -> Option<Self> {
        match kind {
            Kind::Document | Kind::Pdf => Some(Self::Word),
            Kind::Sheet => Some(Self::Excel),
            Kind::Slides => Some(Self::PowerPoint),
            Kind::Picture | Kind::Sound | Kind::Video => None,
        }
    }

    fn class(self) -> Result<GUID> {
        let name = match self {
            Self::Word => "Word.Application",
            Self::Excel => "Excel.Application",
            Self::PowerPoint => "PowerPoint.Application",
        };
        unsafe { CLSIDFromProgID(&HSTRING::from(name)) }
    }

    fn file(self) -> &'static str {
        match self {
            Self::Word => "WINWORD.EXE",
            Self::Excel => "EXCEL.EXE",
            Self::PowerPoint => "POWERPNT.EXE",
        }
    }

    /// The collection of its open files.
    fn files(self) -> &'static str {
        match self {
            Self::Word => "Documents",
            Self::Excel => "Workbooks",
            Self::PowerPoint => "Presentations",
        }
    }

    /// `DisplayAlerts` that asks nothing.
    fn quiet(self) -> VARIANT {
        match self {
            Self::Word => 0.into(),
            Self::Excel => false.into(),
            Self::PowerPoint => 1.into(),
        }
    }
}

/// Whether the Office that is needed for this kind is installed.
pub fn can(kind: Kind) -> bool {
    Program::of(kind).is_some_and(|program| program.class().is_ok())
}

/// Lets others stop an Office that is at work.
#[derive(Clone, Default)]
pub struct Control {
    /// The process that was started for this, or zero.
    process: Arc<AtomicU32>,
    halt: Arc<AtomicBool>,
}

impl Control {
    /// Ends the Office that was started for this, unless the user sees something
    /// in it: a file they opened meanwhile may have landed there.
    pub fn stop(&self) {
        self.halt.store(true, Ordering::Relaxed);
        let process = self.process.load(Ordering::Relaxed);
        if process != 0 && !shows_a_window(process) {
            if let Err(error) = end_process(process) {
                log::debug!("Office had gone already: {error}");
            }
        }
    }
}

/// A left-out argument.
fn nothing() -> VARIANT {
    VARIANT {
        Anonymous: VARIANT_0 {
            Anonymous: ManuallyDrop::new(VARIANT_0_0 {
                vt: VT_ERROR,
                Anonymous: VARIANT_0_0_0 {
                    scode: DISP_E_PARAMNOTFOUND.0,
                },
                ..Default::default()
            }),
        },
    }
}

fn text(path: &Path) -> VARIANT {
    VARIANT::from(path.to_string_lossy().as_ref())
}

/// Something in Office, whose parts are used by their names.
struct Object<'a>(IDispatch, &'a Control);

impl<'a> Object<'a> {
    fn invoke(&self, name: &str, how: DISPATCH_FLAGS, arguments: &[VARIANT]) -> Result<VARIANT> {
        // The last one goes first.
        let mut arguments: Vec<VARIANT> = arguments.iter().rev().cloned().collect();
        let mut put = DISPID_PROPERTYPUT;
        let mut parameters = DISPPARAMS {
            rgvarg: arguments.as_mut_ptr(),
            cArgs: arguments.len() as u32,
            ..Default::default()
        };
        if how == DISPATCH_PROPERTYPUT {
            parameters.rgdispidNamedArgs = &mut put;
            parameters.cNamedArgs = 1;
        }
        let name = HSTRING::from(name);
        let none = GUID::zeroed();
        let started = Instant::now();
        loop {
            let mut id = 0;
            let mut answer = VARIANT::default();
            let mut problem = EXCEPINFO::default();
            // SAFETY: everything that is pointed at outlives the call.
            let done = unsafe {
                self.0
                    .GetIDsOfNames(&none, &PCWSTR(name.as_ptr()), 1, 0, &mut id)
                    .and_then(|()| {
                        let (answer, problem) = (Some(&raw mut answer), Some(&raw mut problem));
                        self.0
                            .Invoke(id, &none, 0, how, &parameters, answer, problem, None)
                    })
            };
            let code = match (&done, problem.scode) {
                (Err(error), 0) => error.code(),
                (_, code) => HRESULT(code),
            };
            // SAFETY: filled by this call or empty, and not used after this.
            unsafe {
                ManuallyDrop::drop(&mut problem.bstrSource);
                ManuallyDrop::drop(&mut problem.bstrDescription);
                ManuallyDrop::drop(&mut problem.bstrHelpFile);
            }
            let hurry = self.1.halt.load(Ordering::Relaxed);
            let patience = if hurry { HURRY } else { PATIENCE };
            let busy = [RPC_E_CALL_REJECTED, RPC_E_SERVERCALL_RETRYLATER, EXCEL_BUSY];
            match done {
                Ok(()) => return Ok(answer),
                Err(_) if busy.contains(&code) && started.elapsed() < patience => {
                    thread::sleep(AGAIN);
                }
                // Its own description names the file, which stays out of the log.
                Err(_) => return Err(NativeError::new(code, name.to_string_lossy())),
            }
        }
    }

    fn call(&self, name: &str, arguments: &[VARIANT]) -> Result<VARIANT> {
        self.invoke(name, DISPATCH_METHOD | DISPATCH_PROPERTYGET, arguments)
    }

    fn set(&self, name: &str, value: VARIANT) -> Result<()> {
        self.invoke(name, DISPATCH_PROPERTYPUT, &[value]).map(drop)
    }

    fn object(&self, name: &str, arguments: &[VARIANT]) -> Result<Object<'a>> {
        IDispatch::try_from(&self.call(name, arguments)?).map(|object| Object(object, self.1))
    }

    fn number(&self, name: &str) -> Result<i32> {
        i32::try_from(&self.call(name, &[])?)
    }

    fn words(&self, name: &str) -> Result<String> {
        BSTR::try_from(&self.call(name, &[])?).map(|words| words.to_string())
    }
}

struct Process {
    id: u32,
    parent: u32,
    name: String,
}

/// The names of all running programs, as Task Manager lists them.
fn processes() -> Vec<Process> {
    let mut all = Vec::new();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return all;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let name = &entry.szExeFile;
            let end = name.iter().position(|&c| c == 0).unwrap_or(name.len());
            all.push(Process {
                id: entry.th32ProcessID,
                parent: entry.th32ParentProcessID,
                name: String::from_utf16_lossy(&name[..end]),
            });
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    all
}

/// The one Windows started for us: it was not there before, and a Windows service
/// started it, which no program is that the user opens.
fn started_for_us(file: &str, before: &[u32], now: &[Process]) -> Option<u32> {
    let is = |process: &Process, name: &str| process.name.eq_ignore_ascii_case(name);
    let by_service = |parent: u32| {
        now.iter()
            .any(|process| process.id == parent && is(process, "svchost.exe"))
    };
    now.iter()
        .find(|process| {
            is(process, file) && !before.contains(&process.id) && by_service(process.parent)
        })
        .map(|process| process.id)
}

/// Whether the user sees a window of Office; a mere question is none.
fn shows_a_window(process: u32) -> bool {
    const MAIN: [&str; 4] = ["OpusApp", "XLMAIN", "PPTFrameClass", "PP12FrameClass"];

    unsafe extern "system" fn look(window: HWND, question: LPARAM) -> BOOL {
        // SAFETY: the pair below, which outlives the enumeration.
        let (process, found) = unsafe { &mut *(question.0 as *mut (u32, bool)) };
        let mut owner = 0;
        unsafe {
            GetWindowThreadProcessId(window, Some(&mut owner));
            if owner == *process && IsWindowVisible(window).as_bool() {
                let mut class = [0u16; 32];
                let length = GetClassNameW(window, &mut class).max(0) as usize;
                let class = String::from_utf16_lossy(&class[..length]);
                *found |= MAIN.contains(&class.as_str());
            }
        }
        (!*found).into()
    }
    let mut question = (process, false);
    unsafe {
        let _ = EnumWindows(Some(look), LPARAM(&raw mut question as isize));
    }
    question.1
}

/// The next file must not go to one that is closing.
fn wait_until_gone(process: u32) {
    unsafe {
        if let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE, false, process) {
            WaitForSingleObject(process, LEAVING.as_millis() as u32);
            let _ = CloseHandle(process);
        }
    }
}

struct Office<'a> {
    program: Program,
    application: Object<'a>,
    /// It was started for this, and nobody else uses it.
    own: bool,
}

impl<'a> Office<'a> {
    fn open(program: Program, control: &'a Control) -> Result<Self> {
        let class = program.class()?;
        let before: Vec<u32> = processes()
            .iter()
            .filter(|process| process.name.eq_ignore_ascii_case(program.file()))
            .map(|process| process.id)
            .collect();
        let application = unsafe { CoCreateInstance(&class, None, CLSCTX_LOCAL_SERVER) }?;
        let application = Object(application, control);
        let process = started_for_us(program.file(), &before, &processes()).unwrap_or(0);
        control.process.store(process, Ordering::Relaxed);
        let look = || {
            let files = application.object(program.files(), &[])?.number("Count")?;
            // PowerPoint says -1 for yes and the others true, which is the same.
            Ok((files, application.number("Visible")? != 0))
        };
        // One that answers nothing, such as without a licence, would stay unseen
        // for good.
        let (files, seen) = look().inspect_err(|_: &NativeError| control.stop())?;
        let office = Self {
            program,
            application,
            own: !seen && files == 0,
        };
        if office.own {
            office.application.set("DisplayAlerts", program.quiet())?;
        } else if program != Program::PowerPoint {
            // There is only ever one PowerPoint, and it opens files without a
            // window. In the user's Word or Excel, the copy would pop up.
            return Err(NativeError::new(RPC_E_CALL_REJECTED, "in use"));
        }
        Ok(office)
    }

    /// With macros off. What the program did about them before is put back.
    fn open_file(&self, file: &Path) -> Result<Object<'a>> {
        const MACROS: &str = "AutomationSecurity";
        let before = self.application.call(MACROS, &[])?;
        self.application.set(MACROS, MACROS_OFF.into())?;
        let opened = self.open_safely(file);
        if let Err(error) = self.application.set(MACROS, before) {
            log::debug!("Office: {error}");
        }
        opened
    }

    /// Only to read, and never with a question.
    fn open_safely(&self, file: &Path) -> Result<Object<'a>> {
        let files = self.application.object(self.program.files(), &[])?;
        let (yes, no): (VARIANT, VARIANT) = (true.into(), false.into());
        match self.program {
            Program::Word => {
                let arguments = [text(file), no.clone(), yes, no, NO_PASSWORD.into()];
                files.object("Open", &arguments)
            }
            // The zero leaves links to other files alone.
            Program::Excel => {
                let arguments = [text(file), 0.into(), yes, nothing(), NO_PASSWORD.into()];
                files.object("Open", &arguments)
            }
            Program::PowerPoint => {
                let file = format!("{}::{NO_PASSWORD}::", file.to_string_lossy());
                let arguments = [file.as_str().into(), (-1).into(), 0.into(), 0.into()];
                files.object("Open", &arguments)
            }
        }
    }

    fn close_file(&self, file: &Object) -> Result<VARIANT> {
        match self.program {
            Program::PowerPoint => file.call("Close", &[]),
            // Without saving.
            _ => file.call("Close", &[0.into()]),
        }
    }
}

impl Drop for Office<'_> {
    fn drop(&mut self) {
        if !self.own {
            return;
        }
        let files = self.application.object(self.program.files(), &[]);
        let ended = match files.and_then(|files| files.number("Count")) {
            Ok(0) => self.application.call("Quit", &[]).map(drop),
            // The user opened something and Office put it in here: theirs now.
            Ok(_) => {
                let ask = if self.program == Program::PowerPoint {
                    2
                } else {
                    -1
                };
                self.application
                    .set("DisplayAlerts", ask.into())
                    .and_then(|()| self.application.set("Visible", (-1).into()))
            }
            Err(error) => Err(error),
        };
        if let Err(error) = ended {
            log::debug!("Office: {error}");
        }
    }
}

fn one(file: PathBuf) -> Vec<Made> {
    vec![Made {
        file,
        name: String::new(),
    }]
}

fn word(document: &Object, to: To, folder: &Path) -> Result<Vec<Made>> {
    let file = folder.join(format!("made.{}", to.ending()));
    let format = match to {
        To::Docx => 16,
        To::Rtf => 6,
        To::Txt => 7,
        _ => {
            document.call("ExportAsFixedFormat", &[text(&file), 17.into()])?;
            return Ok(one(file));
        }
    };
    // The fifth keeps it out of the recent files.
    let mut arguments = vec![
        text(&file),
        format.into(),
        nothing(),
        nothing(),
        false.into(),
    ];
    if to == To::Txt {
        arguments.extend((0..6).map(|_| nothing()));
        arguments.push(UTF8.into());
    }
    document.call("SaveAs2", &arguments)?;
    Ok(one(file))
}

/// A CSV file holds one sheet, so each gets its own.
fn excel(book: &Object, to: To, folder: &Path) -> Result<Vec<Made>> {
    let file = folder.join(format!("made.{}", to.ending()));
    match to {
        To::Xlsx => book.call("SaveAs", &[text(&file), 51.into()])?,
        To::Csv => {
            let sheets = book.object("Worksheets", &[])?;
            return (1..=sheets.number("Count")?)
                .map(|index| {
                    let sheet = sheets.object("Item", &[index.into()])?;
                    let name = sheet.words("Name")?;
                    let file = folder.join(format!("{index}.csv"));
                    sheet.call("SaveAs", &[text(&file), 62.into()])?;
                    Ok(Made { file, name })
                })
                .collect();
        }
        _ => book.call("ExportAsFixedFormat", &[0.into(), text(&file)])?,
    };
    Ok(one(file))
}

fn powerpoint(show: &Object, to: To, folder: &Path) -> Result<Vec<Made>> {
    let file = folder.join(format!("made.{}", to.ending()));
    let format = if to == To::Pptx { 24 } else { 32 };
    show.call("SaveAs", &[text(&file), format.into()])?;
    Ok(one(file))
}

/// Makes `to` out of `file`, in this folder. Blocks, sometimes for very long.
pub fn make(
    kind: Kind,
    file: &Path,
    to: To,
    folder: &Path,
    control: &Control,
) -> Result<Vec<Made>> {
    let _com = ComGuard::multithreaded();
    let program = Program::of(kind).ok_or_else(NativeError::empty)?;
    let office = Office::open(program, control)?;
    let made = if control.halt.load(Ordering::Relaxed) {
        Ok(Vec::new())
    } else {
        work(&office, file, to, folder)
    };
    let own = office.own;
    // PowerPoint only goes once nothing holds on to it.
    drop(office);
    if own {
        wait_until_gone(control.process.load(Ordering::Relaxed));
    }
    made
}

fn work(office: &Office, file: &Path, to: To, folder: &Path) -> Result<Vec<Made>> {
    let opened = office.open_file(file)?;
    let made = match office.program {
        Program::Word => word(&opened, to, folder),
        Program::Excel => excel(&opened, to, folder),
        Program::PowerPoint => powerpoint(&opened, to, folder),
    };
    if let Err(error) = office.close_file(&opened) {
        log::debug!("Office: {error}");
    }
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_office_started_for_us_is_ours() {
        let process = |id, parent, name: &str| Process {
            id,
            parent,
            name: name.into(),
        };
        let now = [
            process(1, 0, "svchost.exe"),
            process(2, 0, "explorer.exe"),
            process(10, 1, "WINWORD.EXE"),
            process(11, 2, "winword.exe"),
            process(12, 1, "WinWord.exe"),
        ];
        // The first was there before, and the user opened the second.
        assert_eq!(started_for_us("WINWORD.EXE", &[10], &now), Some(12));
        assert_eq!(started_for_us("WINWORD.EXE", &[10, 12], &now), None);
        assert_eq!(started_for_us("EXCEL.EXE", &[], &now), None);
    }

    #[test]
    fn this_test_runs_without_a_window_of_office() {
        let own = std::process::id();
        assert!(processes().iter().any(|process| process.id == own));
        assert!(!shows_a_window(own));
        assert!(!can(Kind::Video));
    }
}
