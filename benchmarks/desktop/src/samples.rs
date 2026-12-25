use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

const MIB: u64 = 1 << 20;
const CHUNK: u64 = MIB / 2;
type Samples = &'static [(&'static str, u64)];

#[derive(Clone)]
pub struct Fixture {
    pub name: &'static str,
    path: PathBuf,
    files: Samples,
}

fn entries(name: &str) -> Option<(&'static str, Samples)> {
    match name {
        "S0" => Some(("S0", &[])),
        "S1" => Some(("S1", &[("main.go", MIB)])),
        "S2" => Some((
            "S2",
            &[
                ("g0/p0/src/domain/order/cases/item-00000.ts", 10486),
                ("g0/p0/src/domain/order/cases/item-00001.go", 10486),
                ("g0/p0/src/domain/order/cases/item-00002.py", 10486),
                ("g0/p0/src/domain/order/cases/item-00003.rs", 10486),
                ("g0/p0/src/domain/order/cases/item-00004.java", 10486),
            ],
        )),
        "S4" => Some((
            "S4",
            &[
                ("long.json", 20 * MIB),
                ("events.log", 100 * MIB),
                ("all-bytes.bin", 256),
                ("invalid.txt", 6),
                ("S1/main.go", MIB),
            ],
        )),
        _ => None,
    }
}

impl Fixture {
    pub fn new(root: PathBuf) -> Result<Self, &'static str> {
        let path = root.canonicalize().map_err(|_| "missing root")?;
        let base = path.parent().ok_or("missing base")?;
        if !base.join("manifest.json").is_file() {
            return Err("generate a fresh fixture first");
        }
        let (name, files) = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(entries)
            .ok_or("unsupported sample")?;
        Ok(Self { name, path, files })
    }

    // Only a fixed ID and an aligned chunk can cross this experiment's IPC boundary.
    pub fn read(&self, index: usize, offset: u64) -> Result<Vec<u8>, &'static str> {
        let &(name, length) = self.files.get(index).ok_or("unknown file")?;
        if offset >= length || !offset.is_multiple_of(CHUNK) {
            return Err("invalid offset");
        }
        let path = if self.name == "S4" && name == "S1/main.go" {
            self.path.parent().ok_or("missing base")?.join(name)
        } else {
            self.path.join(name)
        };
        if path.canonicalize().as_ref().ok() != Some(&path) {
            return Err("unexpected file identity");
        }
        let mut file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)
            .map_err(|_| "cannot open sample")?;
        let info = file.metadata().map_err(|_| "cannot stat sample")?;
        if !info.is_file() || info.len() != length {
            return Err("sample changed");
        }
        file.seek(SeekFrom::Start(offset))
            .map_err(|_| "seek failed")?;
        let mut bytes = vec![0; CHUNK.min(length - offset) as usize];
        file.read_exact(&mut bytes)
            .map_err(|_| "incomplete sample")?;
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::symlink;

    #[test]
    fn r6_bounds_reads_and_rejects_changed_fixtures() {
        let base = std::env::temp_dir().join(format!("eddie-probe-test-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        fs::create_dir(base.join("S1")).unwrap();
        fs::write(base.join("manifest.json"), "{}").unwrap();
        let path = base.join("S1/main.go");
        fs::write(&path, vec![b'x'; MIB as usize]).unwrap();
        let data = Fixture::new(base.join("S1")).unwrap();
        assert_eq!(data.read(0, CHUNK).unwrap().len(), CHUNK as usize);
        assert!(data.read(0, 1).is_err());
        assert!(data.read(0, MIB).is_err());
        assert!(data.read(1, 0).is_err());
        fs::write(&path, b"changed").unwrap();
        assert!(data.read(0, 0).is_err());
        fs::remove_file(&path).unwrap();
        symlink("../manifest.json", &path).unwrap();
        assert!(data.read(0, 0).is_err());
        assert!(entries("S7").is_none());
        fs::remove_dir_all(base).unwrap();
    }
}
