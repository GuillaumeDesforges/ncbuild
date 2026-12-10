use std::fs::File;
use std::io::Read;
use std::path::Path;

use anyhow::{anyhow, Context, Result};
use sha2::{Digest, Sha256};

/// Hash the contents of every input path, in the given order.
///
/// Store paths are content-addressed: `Store::build_hash` folds the
/// digest produced here into the store-path hash, so changing an
/// input's contents changes the store path.
///
/// Hashing scheme: one SHA-256 over, for each input in the order the
/// recipe lists it, the content of the path:
///
/// - a file contributes the literal `file`, a NUL, the file length in
///   bytes as a 64-bit little-endian integer, then the file bytes
/// - a directory contributes the literal `dir`, a NUL, then for each
///   entry sorted by name bytes, the entry name, a NUL, and the
///   recursively hashed entry
///
/// The scheme is content-only: modification times, permissions and
/// ownership are ignored, so identical contents hash identically on
/// any machine. Input paths themselves are not part of the digest;
/// they are covered by the recipe hash, which includes the `inputs`
/// list. Symlinks are followed: a link hashes as its target. Any
/// other file type (socket, fifo, device) is an error.
pub fn hash(inputs: &[String]) -> Result<String> {
    let mut hasher = Sha256::new();
    for input in inputs {
        hash_path(&mut hasher, Path::new(input))
            .with_context(|| format!("failed to hash input {}", input))?;
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Fold one path's content into `hasher`. The framing literals and the
/// length prefix keep the stream unambiguous: a file cannot be
/// confused with a directory, and concatenated contents cannot be
/// re-split into a different input list.
fn hash_path(hasher: &mut Sha256, path: &Path) -> Result<()> {
    let metadata = std::fs::metadata(path)
        .with_context(|| format!("failed to read the metadata of {}", path.display()))?;
    if metadata.is_dir() {
        hasher.update(b"dir\0");
        let mut entries: Vec<std::fs::DirEntry> = std::fs::read_dir(path)
            .with_context(|| format!("failed to read the directory {}", path.display()))?
            .collect::<std::result::Result<_, _>>()
            .with_context(|| format!("failed to list the directory {}", path.display()))?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            hasher.update(entry.file_name().as_encoded_bytes());
            hasher.update(b"\0");
            hash_path(hasher, &entry.path())?;
        }
    } else if metadata.is_file() {
        hasher.update(b"file\0");
        hasher.update(&metadata.len().to_le_bytes());
        let mut file =
            File::open(path).with_context(|| format!("failed to open {}", path.display()))?;
        let mut buffer = [0u8; 65536];
        loop {
            let read = file
                .read(&mut buffer)
                .with_context(|| format!("failed to read {}", path.display()))?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
        }
    } else {
        return Err(anyhow!(
            "{} is not a regular file or directory: sockets, fifos and devices cannot be hashed",
            path.display()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// Create a fresh temp directory for one test.
    fn temp_dir_for(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ncbuild-input-hash-test-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("failed to create test dir");
        dir
    }

    fn input(path: &Path) -> String {
        path.to_str().expect("test path is UTF-8").to_string()
    }

    #[test]
    fn empty_inputs_hash_to_sha256_of_nothing() {
        assert_eq!(
            hash(&[]).unwrap(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn file_content_change_changes_hash() {
        let dir = temp_dir_for("file-change");
        let file = dir.join("input.txt");
        std::fs::write(&file, b"one").unwrap();
        let first = hash(&[input(&file)]).unwrap();
        std::fs::write(&file, b"two").unwrap();
        let second = hash(&[input(&file)]).unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn same_contents_same_hash() {
        // Identical contents hash identically regardless of the path,
        // so the same recipe and inputs yield the same store path on
        // any machine.
        let dir = temp_dir_for("same-contents");
        let first = dir.join("first.txt");
        let second = dir.join("second-copy.txt");
        std::fs::write(&first, b"same").unwrap();
        std::fs::write(&second, b"same").unwrap();
        assert_eq!(
            hash(&[input(&first)]).unwrap(),
            hash(&[input(&second)]).unwrap()
        );
    }

    #[test]
    fn directory_hash_ignores_mtime_and_permissions() {
        let dir = temp_dir_for("content-only");
        let file = dir.join("file.txt");
        std::fs::write(&file, b"content").unwrap();
        let before = hash(&[input(&dir)]).unwrap();

        // mtime and permission changes must not change the digest.
        let past = std::time::SystemTime::UNIX_EPOCH;
        let ftime = std::fs::File::open(&file).unwrap();
        ftime.set_times(std::fs::FileTimes::new().set_accessed(past).set_modified(past)).unwrap();
        drop(ftime);
        let mut permissions = std::fs::metadata(&file).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&file, permissions).unwrap();

        assert_eq!(before, hash(&[input(&dir)]).unwrap());
    }

    #[test]
    fn directory_entry_order_does_not_matter() {
        let first = temp_dir_for("order-a");
        let second = temp_dir_for("order-b");
        for file in ["b.txt", "a.txt", "c.txt"] {
            std::fs::write(first.join(file), file.as_bytes()).unwrap();
        }
        for file in ["c.txt", "b.txt", "a.txt"] {
            std::fs::write(second.join(file), file.as_bytes()).unwrap();
        }
        assert_eq!(
            hash(&[input(&first)]).unwrap(),
            hash(&[input(&second)]).unwrap()
        );
    }

    #[test]
    fn directory_content_change_changes_hash() {
        let dir = temp_dir_for("dir-change");
        std::fs::create_dir_all(dir.join("nested/deep")).unwrap();
        std::fs::write(dir.join("nested/deep/file.txt"), b"one").unwrap();
        let first = hash(&[input(&dir)]).unwrap();
        std::fs::write(dir.join("nested/deep/file.txt"), b"two").unwrap();
        assert_ne!(first, hash(&[input(&dir)]).unwrap());
    }

    #[test]
    fn renamed_directory_entry_changes_hash() {
        let dir = temp_dir_for("dir-rename");
        std::fs::write(dir.join("name.txt"), b"content").unwrap();
        let first = hash(&[input(&dir)]).unwrap();
        std::fs::rename(dir.join("name.txt"), dir.join("other.txt")).unwrap();
        assert_ne!(first, hash(&[input(&dir)]).unwrap());
    }

    #[test]
    fn missing_input_fails() {
        let err = hash(&["/nonexistent/ncbuild-input-hash-test/input".to_string()]).unwrap_err();
        assert!(err.to_string().contains("failed to hash input"));
    }
}
