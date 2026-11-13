//! Native file selection runs outside the render/event loop. No project is changed here.
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
};
#[derive(Clone, Copy, Debug)]
pub enum Purpose {
    Open,
    SaveAs,
    New(crate::templates::Template),
    Import,
}
type Selection = Result<Option<PathBuf>, String>;
type Pending = (Purpose, mpsc::Receiver<Selection>);
#[derive(Default)]
pub struct Picker {
    pub owner: usize,
    pending: Option<Pending>,
    pub busy: bool,
}
impl Picker {
    pub fn with_owner(owner: usize) -> Self {
        Self {
            owner,
            ..Default::default()
        }
    }
    pub fn request(&mut self, purpose: Purpose, path: &Path) -> Result<(), String> {
        if self.pending.is_some() {
            return Err("Dosya seçici zaten açık.".into());
        }
        let path = path.to_path_buf();
        let owner = self.owner;
        let (sender, receiver) = mpsc::sync_channel(1);
        self.pending = Some((purpose, receiver));
        self.busy = true;
        std::thread::spawn(move || {
            let outcome = select(owner, purpose, &path).map_err(|e| format!("{e:#}"));
            let _ = sender.send(outcome);
        });
        Ok(())
    }
    pub fn poll(&mut self) -> Option<(Purpose, Result<Option<PathBuf>, String>)> {
        let (purpose, receiver) = self.pending.as_ref()?;
        let outcome = match receiver.try_recv() {
            Ok(value) => value,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(_) => Err("Dosya seçici beklenmedik biçimde kapandı.".into()),
        };
        let purpose = *purpose;
        self.pending = None;
        self.busy = false;
        Some((purpose, outcome))
    }
}
#[cfg(windows)]
fn select(owner: usize, purpose: Purpose, path: &Path) -> anyhow::Result<Option<PathBuf>> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let save = matches!(purpose, Purpose::SaveAs | Purpose::New(_));
    let title = match purpose {
        Purpose::Open => "TÖRÜTGEN projesini aç",
        Purpose::SaveAs => "Yeni adla kaydet · mevcut dosyalar korunur",
        Purpose::New(_) => "Yeni proje adı · bu adla ayrı klasör oluşturulur",
        Purpose::Import => "İçe aktarılacak kaynağı seç",
    };
    let filters = if matches!(purpose, Purpose::Import) {
        "Desteklenen varlıklar\0*.glb;*.gltf;*.png;*.jpg;*.jpeg;*.rhai;*.wav\0Tüm dosyalar\0*.*\0\0"
    } else {
        "TÖRÜTGEN sahnesi\0*.scene.json\0\0"
    };
    let title: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
    let filters: Vec<u16> = filters.encode_utf16().collect();
    let initial = path.parent().unwrap_or(Path::new("."));
    let initial: Vec<u16> = initial.as_os_str().encode_wide().chain(Some(0)).collect();
    let name = if save {
        "my-game.scene.json".into()
    } else {
        path.file_name().unwrap_or_default().to_os_string()
    };
    let name: Vec<u16> = name.encode_wide().collect();
    let mut file = vec![0u16; 32768];
    let count = name.len().min(file.len() - 1);
    file[..count].copy_from_slice(&name[..count]);
    // SAFETY: the Win32 structure consists of nullable handles/pointers, scalar flags and optional callbacks.
    // All borrowed UTF-16 buffers live until the blocking dialog returns on this worker thread.
    let mut dialog: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = owner as *mut std::ffi::c_void;
    dialog.lpstrFilter = filters.as_ptr();
    dialog.nFilterIndex = 1;
    dialog.lpstrFile = file.as_mut_ptr();
    dialog.nMaxFile = file.len() as u32;
    dialog.lpstrInitialDir = initial.as_ptr();
    dialog.lpstrTitle = title.as_ptr();
    dialog.Flags = OFN_EXPLORER
        | OFN_NOCHANGEDIR
        | OFN_PATHMUSTEXIST
        | if save { 0 } else { OFN_FILEMUSTEXIST };
    // SAFETY: all structure pointers above are valid and its size matches the linked Windows API.
    let selected = unsafe {
        if save {
            GetSaveFileNameW(&mut dialog)
        } else {
            GetOpenFileNameW(&mut dialog)
        }
    };
    if selected == 0 {
        // SAFETY: this thread owns the immediately preceding common-dialog call.
        let code = unsafe { CommDlgExtendedError() };
        anyhow::ensure!(
            code == 0,
            "NATIVE_DIALOG_ERROR: Windows common dialog returned 0x{code:08x}"
        );
        return Ok(None);
    }
    let length = file
        .iter()
        .position(|c| *c == 0)
        .ok_or_else(|| anyhow::anyhow!("NATIVE_DIALOG_ERROR: unterminated filename"))?;
    let mut selected = PathBuf::from(std::ffi::OsString::from_wide(&file[..length]));
    if save
        && !selected
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .ends_with(".scene.json")
    {
        let mut name = selected.file_name().unwrap_or_default().to_os_string();
        name.push(".scene.json");
        selected.set_file_name(name);
    }
    Ok(Some(selected))
}
#[cfg(not(windows))]
fn select(_: usize, _: Purpose, _: &Path) -> anyhow::Result<Option<PathBuf>> {
    anyhow::bail!("NATIVE_DIALOG_UNAVAILABLE: use the path entry on this platform")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancelled_picker_has_no_path_or_project_side_effect() {
        let (sender, receiver) = mpsc::sync_channel(1);
        let mut picker = Picker {
            pending: Some((Purpose::Open, receiver)),
            busy: true,
            ..Default::default()
        };
        sender.send(Ok(None)).unwrap();
        assert!(matches!(picker.poll(), Some((Purpose::Open, Ok(None)))));
        assert!(!picker.busy);
        assert!(picker.poll().is_none());
    }
    #[test]
    fn only_one_picker_can_be_open_and_channel_failure_is_reported() {
        let (sender, receiver) = mpsc::sync_channel(1);
        let mut picker = Picker {
            pending: Some((Purpose::Open, receiver)),
            busy: true,
            ..Default::default()
        };
        assert!(picker.request(Purpose::Open, Path::new("unused")).is_err());
        drop(sender);
        assert!(matches!(picker.poll(), Some((_, Err(_)))));
        assert!(!picker.busy);
    }
}
