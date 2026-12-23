use std::path::{Path, PathBuf};
use std::{env, fs};

/// The icon, in the format of the linker. Made by `assets/make_icon.py`.
const ICON: &str = "assets/icon.res";

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed={ICON}");
    let target = env::var("TARGET").expect("set by cargo");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("set by cargo"));

    let gnullvm = target.ends_with("-windows-gnullvm");
    if gnullvm {
        link_opengl(&out);
    }
    // The linker of the plain `gnu` toolchain cannot read `.res` files.
    if gnullvm || target.ends_with("-windows-msvc") {
        let res = out.join("program.res");
        let mut content = fs::read(ICON).expect(ICON);
        content.extend(version_resource());
        fs::write(&res, content).expect("OUT_DIR is writable");
        println!("cargo::rustc-link-arg-bins={}", res.display());
    }
}

/// The `gnullvm` toolchain has no import library for `opengl32`, but its linker
/// can link against the DLL that comes with Windows.
///
/// The DLL is copied to a folder of its own because `System32` also holds an old
/// `msvcrt.dll`, which would replace the C runtime of the toolchain. The copy is
/// only read by the linker: the program loads the DLL of Windows.
fn link_opengl(out: &Path) {
    let Some(windows) = env::var_os("SystemRoot") else {
        return;
    };
    let dll = PathBuf::from(windows).join("System32").join("opengl32.dll");
    fs::copy(&dll, out.join("opengl32.dll")).expect("opengl32.dll comes with Windows");
    println!("cargo::rustc-link-search=native={}", out.display());
}

/// The name and version shown by Explorer, as one more entry of the icon file.
/// Written here to follow `Cargo.toml`; the usual tools need a Windows SDK.
///
/// Format: <https://learn.microsoft.com/windows/win32/menurc/resourceheader>
fn version_resource() -> Vec<u8> {
    const RT_VERSION: u16 = 16;
    let data = version_info();
    let mut res = Vec::new();
    res.extend((data.len() as u32).to_le_bytes());
    res.extend(32u32.to_le_bytes()); // header size
    for ordinal in [RT_VERSION, 1] {
        res.extend(0xffffu16.to_le_bytes());
        res.extend(ordinal.to_le_bytes());
    }
    res.extend([0; 16]); // version, flags and language
    res.extend(data);
    res.resize(res.len().next_multiple_of(4), 0);
    res
}

/// Format: <https://learn.microsoft.com/windows/win32/menurc/vs-versioninfo>
fn version_info() -> Vec<u8> {
    const NAME: &str = "Steam Voucher Helper";
    const ENGLISH: u16 = 0x0409;
    const UTF_16: u16 = 1200;

    let version = env!("CARGO_PKG_VERSION");
    let [major, minor, patch] = ["MAJOR", "MINOR", "PATCH"].map(|part| {
        let value = env::var(format!("CARGO_PKG_VERSION_{part}")).expect("set by cargo");
        value.parse::<u32>().expect("a number")
    });
    let number = [major << 16 | minor, patch << 16];
    let fixed: Vec<u8> = [
        0xfeef_04bd, // signature
        0x0001_0000, // format version
        number[0],
        number[1], // file version
        number[0],
        number[1], // product version
        0x3f,
        0,           // no special flag
        0x0004_0004, // Windows NT
        1,           // application
        0,
        0,
        0,
    ]
    .iter()
    .flat_map(|field| field.to_le_bytes())
    .collect();

    let strings = [
        ("FileDescription", NAME),
        ("FileVersion", version),
        ("LegalCopyright", "MIT License"),
        ("ProductName", NAME),
        ("ProductVersion", version),
    ]
    .map(|(key, value)| version_block(key, Value::Text(value), &[]));
    let table = format!("{ENGLISH:04x}{UTF_16:04x}");
    let table = version_block(&table, Value::Text(""), &strings);
    let language = [ENGLISH.to_le_bytes(), UTF_16.to_le_bytes()].concat();
    let language = version_block("Translation", Value::Binary(&language), &[]);
    version_block(
        "VS_VERSION_INFO",
        Value::Binary(&fixed),
        &[
            version_block("StringFileInfo", Value::Text(""), &[table]),
            version_block("VarFileInfo", Value::Text(""), &[language]),
        ],
    )
}

enum Value<'a> {
    Text(&'a str),
    Binary(&'a [u8]),
}

/// Header (length, value length, type), name, value, then nested blocks, all
/// aligned on 4 bytes.
fn version_block(name: &str, value: Value, children: &[Vec<u8>]) -> Vec<u8> {
    let utf16 = |text: &str| -> Vec<u8> {
        let units = text.encode_utf16().chain([0]);
        units.flat_map(u16::to_le_bytes).collect()
    };
    let (kind, length, value) = match value {
        Value::Text("") => (1u16, 0, Vec::new()),
        // The length of a text is counted in characters.
        Value::Text(text) => (1, text.encode_utf16().count() + 1, utf16(text)),
        Value::Binary(bytes) => (0, bytes.len(), bytes.to_vec()),
    };

    let mut block = vec![0; 2];
    block.extend((length as u16).to_le_bytes());
    block.extend(kind.to_le_bytes());
    block.extend(utf16(name));
    for part in [&value].into_iter().chain(children) {
        block.resize(block.len().next_multiple_of(4), 0);
        block.extend(part);
    }
    let total = block.len() as u16;
    block[..2].copy_from_slice(&total.to_le_bytes());
    block
}
