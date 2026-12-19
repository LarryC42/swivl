use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const IMAGE_SUBSYSTEM_WINDOWS_CUI: u16 = 3;

/// Inspects a `.exe` or `.com` file's PE header to determine if it targets
/// the Windows Console subsystem (`IMAGE_SUBSYSTEM_WINDOWS_CUI`).
pub fn is_console_executable(path: &Path) -> bool {
    let Ok(mut file) = File::open(path) else {
        return false;
    };

    let mut dos_header = [0u8; 64];
    if file.read_exact(&mut dos_header).is_err() {
        return false;
    }

    // Check 'MZ' magic
    if dos_header[0] != b'M' || dos_header[1] != b'Z' {
        // Classic .com files without MZ header are 16-bit/console
        if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("com"))
        {
            return true;
        }
        return false;
    }

    let e_lfanew = u32::from_le_bytes([
        dos_header[60],
        dos_header[61],
        dos_header[62],
        dos_header[63],
    ]) as u64;

    if file.seek(SeekFrom::Start(e_lfanew)).is_err() {
        return false;
    }

    // PE signature (4) + COFF header (20) = 24 bytes
    let mut pe_and_coff = [0u8; 24];
    if file.read_exact(&mut pe_and_coff).is_err() {
        return false;
    }

    if &pe_and_coff[0..4] != b"PE\0\0" {
        return false;
    }

    // Optional header starts right after COFF header.
    // Subsystem is at offset 68 in both PE32 and PE32+ optional headers.
    let mut opt_header = [0u8; 70];
    if file.read_exact(&mut opt_header).is_err() {
        return false;
    }

    let subsystem = u16::from_le_bytes([opt_header[68], opt_header[69]]);
    subsystem == IMAGE_SUBSYSTEM_WINDOWS_CUI
}
