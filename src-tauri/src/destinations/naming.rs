use super::*;

fn component(value: &str, max_bytes: usize, max_units: usize) -> String {
    let mut result = String::new();
    let mut units = 0;
    for original in value.chars() {
        let ch = if original.is_control() || "<>:\"/\\|?*".contains(original) {
            '_'
        } else {
            original
        };
        if result.len() + ch.len_utf8() > max_bytes || units + ch.len_utf16() > max_units {
            break;
        }
        result.push(ch);
        units += ch.len_utf16();
    }
    let trimmed = result.trim_matches([' ', '.']);
    let base = trimmed
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_uppercase();
    let reserved = matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
    ) || ["COM", "LPT"].iter().any(|prefix| {
        base.strip_prefix(prefix).is_some_and(|number| {
            matches!(
                number,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    });
    if trimmed.is_empty() {
        "media".into()
    } else if reserved {
        format!("_{trimmed}")
    } else {
        trimmed.to_owned()
    }
}

/// A single portable filename, bounded in both UTF-8 bytes and UTF-16 units.
/// Metadata is literal text: separators, ADS syntax and control characters are removed.
pub fn output_name(
    title: &str,
    media_id: &str,
    extension: &str,
    collision: u16,
) -> Result<String, DestinationError> {
    if extension.is_empty()
        || extension.len() > 12
        || !extension.bytes().all(|ch| ch.is_ascii_alphanumeric())
    {
        return Err(DestinationError::new(ErrorCode::InvalidExtension));
    }
    let title = component(title, 160, 100);
    let id = component(media_id, 40, 32);
    let suffix = if collision == 0 {
        String::new()
    } else {
        format!(" ({collision})")
    };
    Ok(format!(
        "{title} [{id}]{suffix}.{}",
        extension.to_ascii_lowercase()
    ))
}

/// The future executor must write through `file`, never reopen `path` with truncation.
/// Reservation leaves an empty file on disk; its caller owns cleanup on cancellation.
pub struct ReservedOutput {
    pub file: File,
    pub path: PathBuf,
}

impl ValidatedDestination {
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Revalidates immediately before exclusive creation. Estimates are deliberately
    /// not treated as a promise that a complete media download will fit.
    pub fn reserve_output(
        &self,
        title: &str,
        media_id: &str,
        extension: &str,
    ) -> Result<ReservedOutput, DestinationError> {
        let current = validate_with(&self.root, &LocalIo)?;
        if current.root != self.root {
            return Err(DestinationError::new(ErrorCode::InvalidPath));
        }
        for collision in 0..10000 {
            let name = output_name(title, media_id, extension, collision)?;
            let path = self.root.join(&name);
            // Defense in depth: never allow a second path component or absolute filename.
            if Path::new(&name).components().count() != 1
                || path.parent() != Some(self.root.as_path())
            {
                return Err(DestinationError::new(ErrorCode::InvalidPath));
            }
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => return Ok(ReservedOutput { file, path }),
                Err(error)
                    if error.kind() == io::ErrorKind::AlreadyExists
                        || path.symlink_metadata().is_ok() =>
                {
                    continue
                }
                Err(error) => return Err(DestinationError::from_io(error)),
            }
        }
        Err(DestinationError::new(ErrorCode::CollisionLimit))
    }
}

/// Backend entry point for the future executor; UI commands never receive paths.
pub fn validate_destination(path: &Path) -> Result<ValidatedDestination, DestinationError> {
    validate_with(path, &LocalIo)
}
