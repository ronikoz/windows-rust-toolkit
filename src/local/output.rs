use super::Result;
use std::{
    fs::File,
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle},
    path::Path,
};
use windows::Win32::{Foundation::HANDLE, Storage::FileSystem::*};

pub fn create(path: &Path) -> std::io::Result<File> {
    File::options()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .access_mode(FILE_GENERIC_WRITE.0 | DELETE.0)
        .open(path)
}

pub fn discard(file: &File) -> windows::core::Result<()> {
    let info = FILE_DISPOSITION_INFO { DeleteFile: true };
    // SAFETY: the file and fixed-size disposition data live through the synchronous call.
    unsafe {
        SetFileInformationByHandle(
            HANDLE(file.as_raw_handle()),
            FileDispositionInfo,
            std::ptr::from_ref(&info).cast(),
            std::mem::size_of_val(&info) as u32,
        )
    }
}

pub fn publish(file: &File, dest: &Path) -> Result<()> {
    use std::mem::{offset_of, size_of};
    let name: Vec<u16> = dest.as_os_str().encode_wide().collect();
    if name.len() > 32767 || name.contains(&0) {
        return Err("invalid destination".into());
    }
    let bytes = name.len() * 2;
    let length = size_of::<FILE_RENAME_INFO>() + bytes;
    let mut data = vec![0usize; length.div_ceil(size_of::<usize>())];
    let ptr = data.as_mut_ptr().cast::<FILE_RENAME_INFO>();
    // SAFETY: pointer-aligned storage holds the fixed header and UTF-16 tail.
    // Zero flags forbid replacement. Copy using the allocation base, not the one-element field.
    unsafe {
        (*ptr).FileNameLength = bytes as u32;
        let tail = ptr.cast::<u8>().add(offset_of!(FILE_RENAME_INFO, FileName));
        std::ptr::copy_nonoverlapping(name.as_ptr(), tail.cast(), name.len());
        SetFileInformationByHandle(
            HANDLE(file.as_raw_handle()),
            FileRenameInfo,
            ptr.cast(),
            length as u32,
        )?;
    }
    Ok(())
}
