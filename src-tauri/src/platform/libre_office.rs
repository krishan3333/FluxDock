//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Turns documents into other formats with LibreOffice, for computers without
//! Microsoft Office. It runs unseen and with settings of its own, so that one the
//! user has open is left alone.

use std::{
    env,
    ffi::OsString,
    fs, io,
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use windows::{
    core::{w, PWSTR},
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        System::{
            JobObjects::{
                AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
                SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
                JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            },
            Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ},
            Threading::CREATE_NO_WINDOW,
        },
    },
};

use crate::tools::{failed, Halt, Job, Kind, Made, Step, To, LOOK};

/// Where it says it is.
fn registered() -> Option<PathBuf> {
    let mut path = [0u16; 520];
    let mut size = size_of_val(&path) as u32;
    let found = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\LibreOffice\\UNO\\InstallPath"),
            None,
            RRF_RT_REG_SZ,
            None,
            Some(path.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    let path = found
        .is_ok()
        .then(|| unsafe { PWSTR(path.as_mut_ptr()).to_string() })?
        .ok()?;
    (!path.is_empty()).then(|| path.into())
}

fn program() -> Option<PathBuf> {
    let usual = ["ProgramFiles", "ProgramFiles(x86)"]
        .into_iter()
        .filter_map(env::var_os)
        .map(|folder| Path::new(&folder).join("LibreOffice\\program"));
    registered()
        .into_iter()
        .chain(usual)
        .map(|folder| folder.join("soffice.exe"))
        .find(|file| file.is_file())
}

pub fn can(kind: Kind) -> bool {
    kind.is_document() && program().is_some()
}

/// In its own words. The numbers ask for commas, quotes, UTF-8 and every sheet.
fn format(to: To) -> &'static str {
    match to {
        To::Docx => "docx",
        To::Rtf => "rtf",
        To::Txt => "txt:Text (encoded):UTF8",
        To::Xlsx => "xlsx",
        To::Csv => "csv:Text - txt - csv (StarCalc):44,34,76,1,,0,false,true,false,false,false,-1",
        To::Pptx => "pptx",
        _ => "pdf",
    }
}

/// A folder as an address, such as `file:///C:/a%20b`.
fn address(folder: &Path) -> String {
    let mut address = String::from("file:///");
    for byte in folder.to_string_lossy().replace('\\', "/").bytes() {
        if byte.is_ascii_alphanumeric() || b"/:-_.".contains(&byte) {
            address.push(byte.into());
        } else {
            address.push_str(&format!("%{byte:02X}"));
        }
    }
    address
}

fn arguments(kind: Kind, file: &Path, to: To, folder: &Path, settings: &Path) -> Vec<OsString> {
    let mut all: Vec<OsString> =
        vec![format!("-env:UserInstallation={}", address(settings)).into()];
    all.extend(["--headless", "--norestore", "--nolockcheck"].map(OsString::from));
    if kind == Kind::Pdf {
        // Otherwise it takes the text for drawings.
        all.push("--infilter=writer_pdf_import".into());
    }
    all.extend(["--convert-to".into(), format(to).into()]);
    all.extend(["--outdir".into(), folder.into(), file.into()]);
    all
}

/// Ends every process in it when it goes.
struct Group(HANDLE);

impl Group {
    fn new() -> windows::core::Result<Self> {
        unsafe {
            let group = Self(CreateJobObjectW(None, None)?);
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                group.0,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            )?;
            Ok(group)
        }
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// For CSV it adds the name of each sheet: `file-Sheet1.csv`.
fn made(folder: &Path, stem: &str) -> io::Result<Vec<Made>> {
    let mut all: Vec<Made> = fs::read_dir(folder)?
        .flatten()
        .map(|entry| {
            let file = entry.path();
            let own = file
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let name = own
                .strip_prefix(stem)
                .and_then(|rest| rest.strip_prefix('-'))
                .unwrap_or_default();
            Made {
                name: name.to_owned(),
                file,
            }
        })
        .collect();
    all.sort_by(|a, b| a.file.cmp(&b.file));
    Ok(all)
}

/// Makes `to` out of `file`, in this empty folder. `waited` is told how long it
/// has been at it, because LibreOffice does not say how far it is.
pub fn make(
    (kind, file, to): (Kind, &Path, To),
    folder: &Path,
    settings: &Path,
    limit: Duration,
    job: Job,
    waited: &dyn Fn(Duration),
) -> Step<Vec<Made>> {
    fn problem(error: impl std::fmt::Display) -> Halt {
        failed("LibreOffice could not convert that file", error)
    }
    let program = program().ok_or_else(|| problem("it is gone"))?;
    let group = Group::new().map_err(problem)?;
    let mut child = Command::new(program)
        .args(arguments(kind, file, to, folder, settings))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()
        .map_err(problem)?;
    if let Err(error) = unsafe { AssignProcessToJobObject(group.0, HANDLE(child.as_raw_handle())) }
    {
        let _ = child.kill();
        return Err(problem(error));
    }
    let started = Instant::now();
    let ended = loop {
        if let Some(status) = child.try_wait().map_err(problem)? {
            break status;
        }
        job.check()?;
        if started.elapsed() > limit {
            return Err(Halt::Failed("LibreOffice took too long".into()));
        }
        waited(started.elapsed());
        thread::sleep(LOOK);
    };
    // Cut short, what is there may be half a file.
    if !ended.success() {
        return Err(problem(ended));
    }
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    made(folder, &stem).map_err(problem)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_has_settings_of_its_own_and_reads_pdfs_as_text() {
        let ask = |kind, to| {
            let [file, folder, settings] = ["E:\\w\\a b.pdf", "E:\\w\\out", "E:\\w\\own set"];
            arguments(
                kind,
                Path::new(file),
                to,
                Path::new(folder),
                Path::new(settings),
            )
        };
        let pdf = ask(Kind::Pdf, To::Docx);
        assert_eq!(pdf[0], "-env:UserInstallation=file:///E:/w/own%20set");
        assert!(pdf.contains(&"--infilter=writer_pdf_import".into()));
        assert_eq!(pdf.last().unwrap(), "E:\\w\\a b.pdf");
        let plain = ask(Kind::Document, To::Pdf);
        assert!(!plain.contains(&"--infilter=writer_pdf_import".into()));
    }

    #[test]
    fn the_name_of_each_sheet_is_read_off_its_file() {
        let folder = env::temp_dir().join(format!("fluxdock-libre-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        for name in ["a-b-Prices.csv", "a-b-Old.csv"] {
            fs::write(folder.join(name), "1").unwrap();
        }
        let names: Vec<_> = made(&folder, "a-b")
            .unwrap()
            .into_iter()
            .map(|made| made.name)
            .collect();
        assert_eq!(names, ["Old", "Prices"]);
        fs::remove_dir_all(&folder).unwrap();
    }
}
