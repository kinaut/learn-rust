//! Kullanıcının kaldığı yeri işletim sisteminin standart kullanıcı veri dizinine
//! kaydeder ve açılışta geri yükler:
//!   • Windows: `%LOCALAPPDATA%\rust-ogrenme\progress_<dil>.json`
//!   • macOS:   `~/Library/Application Support/rust-ogrenme/progress_<dil>.json`
//!   • Linux:   `$XDG_DATA_HOME/rust-ogrenme/...` veya `~/.local/share/rust-ogrenme/...`

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::icerik::gecerli_dil_kodu_mu;
use crate::kuyruk::Kuyruk;

fn mutlak_ortam_yolu(ad: &str) -> Option<PathBuf> {
    let d = std::env::var_os(ad)?;
    if d.is_empty() {
        return None;
    }
    let p = PathBuf::from(d);
    p.is_absolute().then_some(p)
}

fn veri_taban_dizini() -> PathBuf {
    if let Some(yerel) = mutlak_ortam_yolu("LOCALAPPDATA") {
        return yerel;
    }
    if let Some(xdg) = mutlak_ortam_yolu("XDG_DATA_HOME") {
        return xdg;
    }
    if let Some(ev) = mutlak_ortam_yolu("HOME") {
        if cfg!(target_os = "macos") {
            return ev.join("Library").join("Application Support");
        }
        return ev.join(".local").join("share");
    }
    std::env::temp_dir()
}

pub fn uygulama_veri_dizini() -> PathBuf {
    veri_taban_dizini().join("rust-ogrenme")
}

fn dosya_yolu(dil: &str) -> Option<PathBuf> {
    if !gecerli_dil_kodu_mu(dil) {
        return None;
    }
    Some(uygulama_veri_dizini().join(format!("progress_{dil}.json")))
}

pub enum YuklemeDurumu {
    Yuklendi(Kuyruk),
    Yok,
    /// Bozuk dosya yedeklendi; yedek dosya yolu döner
    BozukYedeklendi(PathBuf),
}

pub fn yukle(dil: &str) -> YuklemeDurumu {
    let Some(yol) = dosya_yolu(dil) else {
        return YuklemeDurumu::Yok;
    };
    let metin = match std::fs::read_to_string(&yol) {
        Ok(m) => m,
        Err(_) => return YuklemeDurumu::Yok,
    };
    match serde_json::from_str::<Kuyruk>(&metin) {
        Ok(k) => YuklemeDurumu::Yuklendi(k),
        Err(_) => {
            let zaman = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let yedek = yol.with_extension(format!("corrupt.{zaman}.json"));
            let _ = std::fs::rename(&yol, &yedek);
            YuklemeDurumu::BozukYedeklendi(yedek)
        }
    }
}

pub fn kaydet(dil: &str, kuyruk: &Kuyruk) {
    let Some(yol) = dosya_yolu(dil) else {
        return;
    };
    if let Ok(json) = serde_json::to_string_pretty(kuyruk) {
        let _ = atomik_yaz(&yol, &json);
    }
}

fn atomik_yaz(yol: &Path, icerik: &str) -> std::io::Result<()> {
    if let Some(ust) = yol.parent() {
        std::fs::create_dir_all(ust)?;
    }
    // Eşzamanlı oturumların çakışmaması için PID + atomik sayaç içeren geçici dosya kullan;
    // std::fs::rename modern Rust'ta Windows MoveFileExW(MOVEFILE_REPLACE_EXISTING) çağırır.
    static SAYAC: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let pid = std::process::id();
    let no = SAYAC.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let gecici = yol.with_extension(format!("json.{pid}.{no}.tmp"));

    {
        let mut f = std::fs::File::create(&gecici)?;
        f.write_all(icerik.as_bytes())?;
        f.sync_all()?;
    }

    // Windows'ta antivirüs/indeksleyici anlık kilidi için rename'i birkaç kez dene
    let mut son_hata = None;
    for deneme in 0..4 {
        match std::fs::rename(&gecici, yol) {
            Ok(()) => return Ok(()),
            Err(e) => {
                son_hata = Some(e);
                std::thread::sleep(Duration::from_millis(15 * (deneme + 1)));
            }
        }
    }
    let _ = std::fs::remove_file(&gecici);
    Err(son_hata.unwrap_or_else(|| std::io::Error::other("rename failed")))
}

pub fn sifirla(dil: &str) {
    if let Some(yol) = dosya_yolu(dil) {
        let _ = std::fs::remove_file(yol);
    }
}

fn dil_tercihi_yolu() -> PathBuf {
    uygulama_veri_dizini().join("language.txt")
}

/// Kullanıcının daha önce seçtiği dili okur (yoksa veya geçersizse `None`).
pub fn kayitli_dil_yukle() -> Option<String> {
    kayitli_dil_yukle_yoldan(&dil_tercihi_yolu())
}

fn kayitli_dil_yukle_yoldan(yol: &Path) -> Option<String> {
    let metin = std::fs::read_to_string(yol).ok()?;
    let kod = metin.trim();
    gecerli_dil_kodu_mu(kod).then(|| kod.to_string())
}

/// Kullanıcının seçtiği dili bir sonraki açılışta hatırlamak üzere atomik olarak kaydeder.
pub fn kayitli_dil_kaydet(dil: &str) {
    let _ = kayitli_dil_kaydet_yola(&dil_tercihi_yolu(), dil);
}

fn kayitli_dil_kaydet_yola(yol: &Path, dil: &str) -> std::io::Result<()> {
    if !gecerli_dil_kodu_mu(dil) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "invalid language code",
        ));
    }
    atomik_yaz(yol, dil)
}

pub fn kayitli_dil_sifirla() {
    let _ = std::fs::remove_file(dil_tercihi_yolu());
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn atomik_yaz_mevcut_dosyanin_uzerine_sorunsuz_yazar() {
        let gecici_kok =
            std::env::temp_dir().join(format!("rust_ogrenme_ilerleme_test_{}", std::process::id()));
        let hedef = gecici_kok.join("progress_tr.json");
        atomik_yaz(&hedef, "{\"adim\":1}").unwrap();
        atomik_yaz(&hedef, "{\"adim\":2}").unwrap();
        assert_eq!(std::fs::read_to_string(&hedef).unwrap(), "{\"adim\":2}");
        let _ = std::fs::remove_dir_all(&gecici_kok);
    }

    #[test]
    fn gecersiz_dil_kodu_dosya_yolu_uretmez() {
        assert!(dosya_yolu("../etc").is_none());
        assert!(dosya_yolu("").is_none());
        assert!(dosya_yolu("tr").is_some());
    }

    #[test]
    fn dil_tercihi_kaydet_yukle_ve_sifirla_sorunsuz_calisir() {
        let gecici_kok = std::env::temp_dir().join(format!(
            "rust_ogrenme_dil_tercihi_test_{}",
            std::process::id()
        ));
        let hedef = gecici_kok.join("language.txt");
        let _ = std::fs::remove_file(&hedef);

        // 1) İlk açılışta kayıt yok
        assert_eq!(kayitli_dil_yukle_yoldan(&hedef), None);
        // 2) Geçersiz dil kodu reddedilmeli
        assert!(kayitli_dil_kaydet_yola(&hedef, "../hack").is_err());
        // 3) İngilizce kaydet -> geri yükle
        kayitli_dil_kaydet_yola(&hedef, "en").unwrap();
        assert_eq!(kayitli_dil_yukle_yoldan(&hedef).as_deref(), Some("en"));
        // 4) Türkçe üzerine kaydet -> geri yükle
        kayitli_dil_kaydet_yola(&hedef, "tr").unwrap();
        assert_eq!(kayitli_dil_yukle_yoldan(&hedef).as_deref(), Some("tr"));
        // 5) Sıfırla -> tekrar None
        std::fs::remove_file(&hedef).unwrap();
        assert_eq!(kayitli_dil_yukle_yoldan(&hedef), None);

        let _ = std::fs::remove_dir_all(&gecici_kok);
    }
}
