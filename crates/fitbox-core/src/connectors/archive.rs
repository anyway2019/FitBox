use std::collections::HashSet;
use std::io::{Cursor, Read};
use std::path::Path;

use super::{CloudProvider, ImportError, ImportItem, ImportPreview, MAX_FILE};

const MAX_ARCHIVE: usize = 128 * 1024 * 1024;

pub(super) fn read_bounded(reader: impl Read, limit: usize) -> Result<Vec<u8>, ImportError> {
    let mut bytes = Vec::new();
    reader
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ImportError::InvalidData)?;
    if bytes.len() > limit {
        return Err(ImportError::TooLarge);
    }
    Ok(bytes)
}

/// A local platform export requires neither network access nor credentials.
pub fn preview_archive(provider: CloudProvider, path: &Path) -> Result<ImportPreview, ImportError> {
    let file = std::fs::File::open(path).map_err(|_| ImportError::Storage)?;
    let bytes = read_bounded(file, MAX_ARCHIVE)?;
    preview_bytes(provider, bytes)
}

fn inflate(bytes: Vec<u8>, limit: usize) -> Result<Vec<u8>, ImportError> {
    if bytes.starts_with(&[0x1f, 0x8b]) {
        read_bounded(flate2::read::MultiGzDecoder::new(bytes.as_slice()), limit)
    } else if bytes.len() > limit {
        Err(ImportError::TooLarge)
    } else {
        Ok(bytes)
    }
}

pub(super) fn preview_bytes(
    provider: CloudProvider,
    bytes: Vec<u8>,
) -> Result<ImportPreview, ImportError> {
    if !bytes.starts_with(b"PK\x03\x04") {
        let fit = inflate(bytes, MAX_FILE)?;
        return Ok(ImportPreview {
            items: vec![ImportItem::checked(provider, fit, false)?],
            skipped: 0,
        });
    }
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| ImportError::InvalidData)?;
    if archive.len() > 10_000 {
        return Err(ImportError::TooLarge);
    }
    let mut items = Vec::new();
    let mut skipped = 0;
    let mut seen = HashSet::new();
    let mut remaining = MAX_ARCHIVE;
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|_| ImportError::InvalidData)?;
        let name = entry
            .name()
            .map_err(|_| ImportError::InvalidData)?
            .to_ascii_lowercase();
        if !name.ends_with(".fit") && !name.ends_with(".fit.gz") {
            continue;
        }
        if entry.enclosed_name().is_none()
            || !entry.is_file()
            || name.split(['/', '\\']).any(|part| part == "..")
        {
            skipped += 1;
            continue;
        }
        // Check actual decoded output, even when the ZIP header understates it.
        let bytes = read_bounded(entry, remaining.min(MAX_FILE))?;
        remaining -= bytes.len();
        let fit = if bytes.starts_with(&[0x1f, 0x8b]) {
            let fit = inflate(bytes, remaining.min(MAX_FILE))?;
            remaining -= fit.len();
            fit
        } else {
            bytes
        };
        match ImportItem::checked(provider, fit, false) {
            Ok(item) if seen.insert(item.name.clone()) => items.push(item),
            _ => skipped += 1,
        }
    }
    if items.is_empty() {
        return Err(ImportError::NoActivity);
    }
    Ok(ImportPreview { items, skipped })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn gzip(bytes: &[u8]) -> Vec<u8> {
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(bytes).unwrap();
        gz.finish().unwrap()
    }

    #[test]
    fn zip_preview_preserves_original_and_only_saves_valid_unique_fit_on_confirmation() {
        let fit = crate::synth::sample_file(Default::default());
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (path, data) in [
            ("activities/one.FIT.GZ", gzip(&fit)),
            ("same.fit", fit.clone()),
            ("../outside.fit", fit.clone()),
            ("nothing.fit", vec![0; 12]),
            ("activities.csv", vec![]),
        ] {
            zip.start_file(path, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&data).unwrap();
        }
        let bytes = zip.finish().unwrap().into_inner();
        let temp = tempfile::tempdir().unwrap();
        let src = temp.path().join("archive.zip");
        std::fs::write(&src, &bytes).unwrap();
        let preview = preview_archive(CloudProvider::Strava, &src).unwrap();
        assert_eq!((preview.items.len(), preview.skipped), (1, 3));
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 1);
        let dir = temp.path().join("imports");
        let (path, activity) = preview.items[0].save(&dir).unwrap();
        assert!(path.starts_with(&dir) && !activity.records.is_empty());
        assert_eq!(std::fs::read(&path).unwrap(), fit);
        assert_eq!(preview.items[0].save(&dir).unwrap().0, path);
        std::fs::write(&path, b"changed").unwrap();
        assert_eq!(
            preview.items[0].save(&dir).unwrap_err(),
            ImportError::Storage
        );
        assert_eq!(std::fs::read(path).unwrap(), b"changed");
        assert_eq!(std::fs::read(src).unwrap(), bytes);
    }

    #[test]
    fn limits_apply_after_inflating_and_corrupt_gzip_fails_closed() {
        assert_eq!(inflate(gzip(&[1; 300]), 64), Err(ImportError::TooLarge));
        assert_eq!(
            inflate(vec![31, 139, 0], 100),
            Err(ImportError::InvalidData)
        );
    }
}
