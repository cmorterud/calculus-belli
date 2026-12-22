//! Names this build of the simulation (`sim_core::BUILD`): a hash of its source and of the data
//! compiled into it. Two builds with the same name play the same match from the same commands, so
//! online play asks for the same name, and a replay says which one recorded it. A change that
//! only rewords a comment names a new build too, which is the safe way round.

use std::path::{Path, PathBuf};

/// Data files compiled into the simulation, from the repository's root: every `include_str!` in
/// `src` that is not a test's (`every_file_compiled_in_names_the_build` keeps this true).
const DATA: [&str; 7] = ["data/units.toml", "data/factions.toml", "data/ai_strategies.toml", "data/scenarios.toml", "data/tutorial.toml", "data/campaign.toml", "data/maps"];

fn files(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_dir() {
        for entry in std::fs::read_dir(path).unwrap_or_else(|error| panic!("{}: {error}", path.display())) {
            files(&entry.expect("a directory lists").path(), out);
        }
    } else {
        out.push(path.to_path_buf());
    }
}

fn main() {
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let root = here.join("../..");
    // The dependency list too: another version of the fixed-point library could round otherwise.
    let mut roots = vec![here.join("src"), here.join("Cargo.toml")];
    roots.extend(DATA.iter().map(|path| root.join(path)));
    let mut found = Vec::new();
    for path in &roots {
        println!("cargo:rerun-if-changed={}", path.display());
        files(path, &mut found);
    }
    // By name with forward slashes and without carriage returns, so that every platform and
    // every checkout of the same commit names the same build.
    let mut named: Vec<(String, PathBuf)> = found.into_iter().map(|path| (path.strip_prefix(&here).expect("under the crate").to_string_lossy().replace('\\', "/"), path)).collect();
    named.sort();
    // FNV-1a, which needs no dependency.
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut write = |bytes: &[u8]| {
        for &byte in bytes.iter().filter(|&&byte| byte != b'\r') {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    for (name, path) in &named {
        write(name.as_bytes());
        write(&[0]);
        write(&std::fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display())));
        write(&[0]);
    }
    println!("cargo:rustc-env=SIM_BUILD={:08x}", (hash >> 32) as u32 ^ hash as u32);
}
