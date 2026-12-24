use std::fmt;
use std::path::{Path, PathBuf};

#[cfg(unix)]
use std::os::unix::ffi::OsStrExt;

/// Failure to turn a dropped path into safe terminal input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DropPathError {
    ControlCharacter,
    #[cfg(windows)]
    InvalidUnicode,
}

impl fmt::Display for DropPathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ControlCharacter => {
                f.write_str("Cannot insert path: filenames with control characters are unsupported")
            },
            #[cfg(windows)]
            Self::InvalidUnicode => {
                f.write_str("Cannot insert path: filename is not valid Unicode")
            },
        }
    }
}

/// Format paths for insertion at a shell prompt.
pub fn format(paths: &[PathBuf]) -> Result<Vec<u8>, DropPathError> {
    let mut output = Vec::new();

    for path in paths {
        format_path(path, &mut output)?;
        output.push(b' ');
    }

    Ok(output)
}

#[cfg(unix)]
fn format_path(path: &Path, output: &mut Vec<u8>) -> Result<(), DropPathError> {
    let path = path.as_os_str().as_bytes();
    if path.iter().any(|&byte| byte < b' ' || byte == b'\x7f') {
        return Err(DropPathError::ControlCharacter);
    }

    if path.iter().all(|&byte| is_safe(byte)) {
        output.extend_from_slice(path);
        return Ok(());
    }

    output.push(b'\'');
    for &byte in path {
        if byte == b'\'' {
            output.extend_from_slice(b"'\\''");
        } else {
            output.push(byte);
        }
    }
    output.push(b'\'');

    Ok(())
}

#[cfg(unix)]
fn is_safe(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
        || matches!(byte, b'_' | b'@' | b'%' | b'+' | b'=' | b':' | b',' | b'.' | b'/' | b'-')
}

#[cfg(windows)]
fn format_path(path: &Path, output: &mut Vec<u8>) -> Result<(), DropPathError> {
    let path = path.to_str().ok_or(DropPathError::InvalidUnicode)?;
    if path.chars().any(|character| character < ' ' || character == '\x7f') {
        return Err(DropPathError::ControlCharacter);
    }

    if path.bytes().all(is_safe) {
        output.extend_from_slice(path.as_bytes());
        return Ok(());
    }

    output.push(b'\'');
    for byte in path.bytes() {
        if byte == b'\'' {
            output.extend_from_slice(b"''");
        } else {
            output.push(byte);
        }
    }
    output.push(b'\'');

    Ok(())
}

#[cfg(windows)]
fn is_safe(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'/' | b'\\' | b':' | b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(paths: &[&str]) -> Vec<PathBuf> {
        paths.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn multiple_paths_are_joined_with_one_trailing_space() {
        #[cfg(unix)]
        assert_eq!(format(&paths(&["/tmp/a", "/tmp/b"])).unwrap(), b"/tmp/a /tmp/b ");

        #[cfg(windows)]
        assert_eq!(format(&paths(&[r"C:\a", r"C:\b"])).unwrap(), br"C:\a C:\b ");
    }

    #[test]
    fn control_characters_reject_the_whole_batch() {
        #[cfg(unix)]
        assert_eq!(format(&paths(&["/tmp/a", "/tmp/b\nc"])), Err(DropPathError::ControlCharacter));

        #[cfg(windows)]
        assert_eq!(format(&paths(&[r"C:\a", "C:\\b\nc"])), Err(DropPathError::ControlCharacter));
    }

    #[cfg(unix)]
    #[test]
    fn unix_paths_are_quoted_without_losing_bytes() {
        use std::ffi::OsStr;

        assert_eq!(format(&paths(&["/tmp/a b"])).unwrap(), b"'/tmp/a b' ");
        assert_eq!(format(&paths(&["/tmp/a'b"])).unwrap(), b"'/tmp/a'\\''b' ");
        assert_eq!(format(&paths(&["/tmp/$HOME"])).unwrap(), b"'/tmp/$HOME' ");
        assert_eq!(format(&paths(&["/tmp/日本"])).unwrap(), "'/tmp/日本' ".as_bytes());

        let path = PathBuf::from(OsStr::from_bytes(b"/tmp/\xff"));
        assert_eq!(format(&[path]).unwrap(), b"'/tmp/\xff' ");
    }

    #[cfg(windows)]
    #[test]
    fn windows_paths_use_powershell_literal_quoting() {
        assert_eq!(format(&paths(&[r"C:\Program Files\a"])).unwrap(), br"'C:\Program Files\a' ");
        assert_eq!(format(&paths(&[r"C:\a'b"])).unwrap(), br"'C:\a''b' ");
        assert_eq!(format(&paths(&[r"C:\$HOME"])).unwrap(), br"'C:\$HOME' ");
    }
}
