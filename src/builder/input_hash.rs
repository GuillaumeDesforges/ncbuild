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
/// Hashing scheme: one SHA-256 over the 32-byte path digest of each
/// input, in the order the recipe lists them. A path digest is the
/// SHA-256 of:
///
/// - a regular file: the literal `file`, a NUL, the file length in
///   bytes as a 64-bit little-endian integer, then exactly that many
///   bytes of content; a file that changes size while being hashed
///   is an error
/// - a directory: the literal `dir`, a NUL, then for each entry
///   sorted by name bytes, the entry name, a NUL, and the entry's
///   32-byte path digest. The fixed child length keeps the encoding
///   unambiguous: a parent's entries can never be re-read as a
///   nested directory's entries
/// - a symlink: the literal `link`, a NUL, then the link target
///   path as written. Like Nix's NAR format, symlinks are hashed as
///   their target, not as the content they point to: a build that
///   reads through a symlink depends on content the hash does not
///   cover, so symlinked data should be a direct input instead
/// - anything else (socket, fifo, device) is an error
///
/// The scheme is content-only: modification times, permissions and
/// ownership are ignored, so identical contents hash identically on
/// any machine. Input paths themselves are not part of the digest;
/// they are covered by the recipe hash, which includes the `inputs`
/// list.
pub fn hash(inputs: &[String]) -> Result<String> {
    let mut hasher = Sha256::new();
    for input in inputs {
        let digest = hash_path(Path::new(input))
            .with_context(|| format!("failed to hash input {}", input))?;
        hasher.update(digest);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// The path digest pinned in the `hash` doc comment: SHA-256 of the
/// type literal, then the content framing for that type.
fn hash_path(path: &Path) -> Result<[u8; 32]> {
    let metadata = std::fs::symlink_metadata(path)
        .with_context(|| format!("failed to read the metadata of {}", path.display()))?;
    let file_type = metadata.file_type();
    let mut hasher = Sha256::new();
    if file_type.is_symlink() {
        hasher.update(b"link\0");
        let target = std::fs::read_link(path)
            .with_context(|| format!("failed to read the symlink {}", path.display()))?;
        hasher.update(target.as_os_str().as_encoded_bytes());
    } else if file_type.is_dir() {
        hasher.update(b"dir\0");
        let mut entries: Vec<std::fs::DirEntry> = std::fs::read_dir(path)
            .with_context(|| format!("failed to read the directory {}", path.display()))?
            .collect::<std::result::Result<_, _>>()
            .with_context(|| format!("failed to list the directory {}", path.display()))?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            hasher.update(entry.file_name().as_encoded_bytes());
            hasher.update(b"\0");
            hasher.update(hash_path(&entry.path())?);
        }
    } else if file_type.is_file() {
        hasher.update(b"file\0");
        hasher.update(&metadata.len().to_le_bytes());
        let mut file =
            File::open(path).with_context(|| format!("failed to open {}", path.display()))?;
        hash_file_content(&mut hasher, &mut file, metadata.len(), path)?;
    } else {
        return Err(anyhow!(
            "{} is not a regular file, directory or symlink: sockets, fifos and devices cannot be hashed",
            path.display()
        ));
    }
    Ok(hasher.finalize().into())
}

/// Hash exactly `len` bytes of `file` into `hasher` and check that the
/// file ends there: the length is part of the framing, so a file that
/// changes size while being hashed would otherwise produce a digest
/// matching neither its old nor its new content.
fn hash_file_content(
    hasher: &mut Sha256,
    file: &mut File,
    len: u64,
    path: &Path,
) -> Result<()> {
    let mut remaining = len;
    let mut buffer = [0u8; 65536];
    while remaining > 0 {
        let want = remaining.min(buffer.len() as u64) as usize;
        let read = file
            .read(&mut buffer[..want])
            .with_context(|| format!("failed to read {}", path.display()))?;
        if read == 0 {
            return Err(anyhow!("{} shrank while being hashed", path.display()));
        }
        hasher.update(&buffer[..read]);
        remaining -= read as u64;
    }
    let extra = file
        .read(&mut buffer)
        .with_context(|| format!("failed to read {}", path.display()))?;
    if extra > 0 {
        return Err(anyhow!("{} grew while being hashed", path.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::os::unix::net::UnixListener;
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
    fn encoding_is_pinned() {
        // Pins the input-hash encoding, like Recipe::hash's
        // hash_is_stable: if this breaks, every store path of a
        // recipe with inputs changes. The values were produced by an
        // independent implementation of the scheme in the `hash`
        // doc comment.
        let bare = temp_dir_for("golden-file").join("input.txt");
        std::fs::write(&bare, b"hello\n").unwrap();
        assert_eq!(
            hash(&[input(&bare)]).unwrap(),
            "cb264772df38865d3755e2e2b87b86e195be86b959dbd9a2a721e08116e798c8"
        );

        // A directory containing a file, an empty directory, a
        // symlink and a nested directory.
        let dir = temp_dir_for("golden-tree");
        std::fs::write(dir.join("b.txt"), b"one").unwrap();
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub/a.txt"), b"two").unwrap();
        std::fs::create_dir_all(dir.join("empty")).unwrap();
        symlink("b.txt", dir.join("link")).unwrap();
        assert_eq!(
            hash(&[input(&dir)]).unwrap(),
            "8c633da80254a5b98996032f44457884337ef72594f64e1aa8667e94562cffb8"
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
    fn directory_entries_cannot_be_reattached_to_a_parent() {
        // Regression test: with an unframed directory encoding, the
        // entries following a nested directory could be re-read as
        // entries inside it, making these two different trees hash
        // identically (same store path for different content).
        let parent = temp_dir_for("reattach-parent");
        std::fs::create_dir_all(parent.join("a")).unwrap();
        std::fs::write(parent.join("a/b.txt"), b"x").unwrap();
        std::fs::write(parent.join("c.txt"), b"y").unwrap();

        let nested = temp_dir_for("reattach-nested");
        std::fs::create_dir_all(nested.join("a")).unwrap();
        std::fs::write(nested.join("a/b.txt"), b"x").unwrap();
        std::fs::write(nested.join("a/c.txt"), b"y").unwrap();

        assert_ne!(
            hash(&[input(&parent)]).unwrap(),
            hash(&[input(&nested)]).unwrap()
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
    fn symlink_hashes_target_not_pointed_content() {
        // Symlinks are hashed as their target path, NAR-style: the
        // pointed-to content is not read, so changing it does not
        // change the digest. The target lives outside the hashed
        // directory; its content is only reachable through the link.
        let outside = temp_dir_for("symlink-target");
        std::fs::write(outside.join("data.txt"), b"one").unwrap();
        let dir = temp_dir_for("symlink");
        symlink("../symlink-target/data.txt", dir.join("link")).unwrap();
        let first = hash(&[input(&dir)]).unwrap();
        std::fs::write(outside.join("data.txt"), b"two").unwrap();
        assert_eq!(first, hash(&[input(&dir)]).unwrap());

        // Changing the target path does change the digest.
        std::fs::remove_file(dir.join("link")).unwrap();
        symlink("../symlink-target/other.txt", dir.join("link")).unwrap();
        assert_ne!(first, hash(&[input(&dir)]).unwrap());
    }

    #[test]
    fn symlink_cycles_are_hashed_not_crashed() {
        // Following symlinks would recurse forever on a cycle; the
        // target-string encoding hashes it like any other symlink.
        let dir = temp_dir_for("symlink-cycle");
        symlink(".", dir.join("self")).unwrap();
        let first = hash(&[input(&dir)]).unwrap();
        assert_eq!(first, hash(&[input(&dir)]).unwrap());
    }

    #[test]
    fn special_file_fails_loudly() {
        let dir = temp_dir_for("special");
        let socket = UnixListener::bind(dir.join("socket")).expect("failed to bind test socket");
        drop(socket);
        let err = hash(&[input(&dir)]).unwrap_err();
        // to_string only carries the outer context; the alternate
        // formatting shows the whole error chain.
        assert!(format!("{:#}", err).contains("cannot be hashed"));
    }

    #[test]
    fn missing_input_fails() {
        let err = hash(&["/nonexistent/ncbuild-input-hash-test/input".to_string()]).unwrap_err();
        assert!(err.to_string().contains("failed to hash input"));
    }
}
