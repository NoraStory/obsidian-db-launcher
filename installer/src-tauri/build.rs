fn main() {
    let manifest = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let payload = manifest.join("../../src-tauri/target/release/obsidian-db.exe");
    let uninstaller = manifest.join("../uninstaller/target/release/obsidian-db-uninstaller.exe");

    if !payload.is_file() {
        panic!(
            "未找到主程序产物：{}。请先在项目根目录运行 npm run tauri -- build --no-bundle。",
            payload.display()
        );
    }
    if !uninstaller.is_file() {
        panic!(
            "未找到卸载入口产物：{}。请先运行 cargo build --release --manifest-path uninstaller/Cargo.toml。",
            uninstaller.display()
        );
    }

    println!("cargo:rerun-if-changed={}", payload.display());
    println!("cargo:rerun-if-changed={}", uninstaller.display());
    tauri_build::build();
}
