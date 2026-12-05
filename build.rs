// `include_dir!` makrosu kararlı (stable) Rust'ta `locales/` altındaki dosya
// değişikliklerini her zaman Cargo'ya bildirmez. Bu betik, `locales/` içindeki
// herhangi bir TOML dosyası değiştiğinde veya eklendiğinde yeniden derlemeyi garanti eder.
fn main() {
    println!("cargo::rerun-if-changed=locales");
}
