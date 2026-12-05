//! Kullanıcının yazdığı kodu GERÇEK Rust derleyicisiyle (`rustc`) derleyip çalıştırır.
//! Kaynak koda hiçbir dil metni gömülmez; tüm hata türleri yapılandırılmış enum olarak döner
//! ve `app.rs` içinde `ui.toml` üzerinden seçili dile çevrilir.
//!
//! Güvenlik önlemleri:
//!   • Her derleme/çalıştırma, kullanıcıya özel izole bir geçici klasörde yapılır
//!     (öğrenci kodu proje dosyalarına `std::fs` ile dokunamaz).
//!   • Zaman aşımında tüm süreç AĞACI öldürülür (Windows: `taskkill /T`, Unix: süreç grubu).
//!   • Boru okumaları süresiz beklenmez; torun süreçler boruyu açık tutsa bile TUI donmaz.
//!   • Çıktı 64 KB'da (rustc JSON tanıları için 1 MB'da) UTF-8 karakter sınırında kesilir.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

static SAYAC: AtomicU64 = AtomicU64::new(0);
const MAKS_CIKTI_BAYT: u64 = 64 * 1024;
const MAKS_TANI_BAYT: u64 = 1024 * 1024;
const CALISMA_ZAMAN_ASIMI: Duration = Duration::from_secs(5);
const DERLEME_ZAMAN_ASIMI: Duration = Duration::from_secs(15);
/// Süreç bittikten sonra boru okuyucularını en fazla bu kadar bekleriz.
const BORU_BEKLEME: Duration = Duration::from_secs(2);
/// Terminal adımlarında çalıştırılmasına izin verilen programlar.
const IZINLI_KOMUTLAR: [&str; 2] = ["rustc", "cargo"];

/// Kullanıcı adına göre ayrışmış üst çalışma klasörü (çok kullanıcılı sistemlerde çakışmaz).
fn calisma_koku() -> PathBuf {
    let kullanici = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect::<String>();
    let ad = if kullanici.is_empty() {
        "rust-ogrenme-calisma".to_string()
    } else {
        format!("rust-ogrenme-calisma-{kullanici}")
    };
    std::env::temp_dir().join(ad)
}

/// Her derleme çağrısına izole bir klasör verir; kapsam (`{ }`) bittiğinde otomatik temizler.
struct GeciciKlasor(PathBuf);

impl GeciciKlasor {
    fn olustur() -> Result<Self, SistemHatasi> {
        let kok = calisma_koku();
        std::fs::create_dir_all(&kok).map_err(|e| SistemHatasi::Dosya(e.to_string()))?;
        let pid = std::process::id();
        // Önceden var olan (ör. saldırganın hazırladığı) bir klasörü asla yeniden kullanma:
        // `create_dir` klasör zaten varsa hata verir, o durumda yeni bir numara dene.
        for _ in 0..16 {
            let id = SAYAC.fetch_add(1, Ordering::Relaxed);
            let d = kok.join(format!("oturum-{pid}-{id}"));
            match std::fs::create_dir(&d) {
                Ok(()) => return Ok(Self(d)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(SistemHatasi::Dosya(e.to_string())),
            }
        }
        Err(SistemHatasi::Dosya(
            "could not create a unique work directory".into(),
        ))
    }

    fn yol(&self) -> &Path {
        &self.0
    }
}

impl Drop for GeciciKlasor {
    fn drop(&mut self) {
        // Windows'ta antivirüs / indeksleyici `.exe` dosyasını kısa süre kilitleyebilir.
        for deneme in 0..4 {
            if std::fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(25 * (deneme + 1)));
        }
    }
}

/// Dil bağımsız sistem hatası türleri (`ui.toml` ile biçimlendirilir).
#[derive(Debug, Clone)]
pub enum SistemHatasi {
    RustcYok(String),
    DerlemeZamanAsimi,
    Dosya(String),
    Calistirma(String),
}

/// Derleyicinin bildirdiği tek bir hata.
#[derive(Debug, Clone)]
pub struct Tani {
    pub kod: Option<String>,
    pub mesaj: String,
    pub metin: String,
}

#[derive(Debug, Clone)]
pub enum Sonuc {
    /// Program 0 çıkış koduyla ve zaman aşımına uğramadan tamamlandı
    Calisti { cikti: String, tasti: bool },
    /// Program panikledi, sıfır dışı kodla çıktı veya zaman aşımına uğradı
    CalismaHatasi {
        cikti: String,
        zaman_asimi: bool,
        tasti: bool,
    },
    /// Derleyici hata verdi
    Derlenmedi { tanilar: Vec<Tani> },
    /// Rust kurulu değil, dosya yazılamadı vb.
    Sistem(SistemHatasi),
}

/// Terminal komutunun sonucu.
#[derive(Debug, Clone)]
pub struct KomutCiktisi {
    pub cikti: String,
    pub basarili: bool,
}

struct HamCikti {
    stdout: String,
    stderr: String,
    basarili: bool,
    zaman_asimi: bool,
    tasti: bool,
}

/// Bayt dizisini geçerli bir UTF-8 karakter sınırında keser (Türkçe harfler ortadan bölünmez).
fn utf8_sinirinda_kes(tampon: &mut Vec<u8>, sinir: usize) {
    if tampon.len() <= sinir {
        return;
    }
    let mut kes = sinir;
    // Devam baytlarını (10xxxxxx) geri sar
    while kes > 0 && (tampon[kes] & 0b1100_0000) == 0b1000_0000 {
        kes -= 1;
    }
    tampon.truncate(kes);
}

/// Bir akıştan en fazla `sinir` bayt okur; fazlasını `sink` içine boşaltır ki
/// alt süreç boru dolduğu için kilitlenmesin (pipe deadlock önlemi).
/// Sonuç bir kanala gönderilir; çağıran taraf süresiz beklemek zorunda kalmaz.
fn sinirli_oku<R: Read + Send + 'static>(
    akis: Option<R>,
    sinir: u64,
) -> mpsc::Receiver<(String, bool)> {
    let (gonder, al) = mpsc::channel();
    std::thread::spawn(move || {
        let Some(akis) = akis else {
            let _ = gonder.send((String::new(), false));
            return;
        };
        let mut tampon = Vec::new();
        let mut sinirli = akis.take(sinir + 1);
        let _ = sinirli.read_to_end(&mut tampon);
        let tasti = tampon.len() as u64 > sinir;
        if tasti {
            utf8_sinirinda_kes(&mut tampon, sinir as usize);
            let mut kalan = sinirli.into_inner();
            let _ = std::io::copy(&mut kalan, &mut std::io::sink());
        }
        let _ = gonder.send((String::from_utf8_lossy(&tampon).into_owned(), tasti));
    });
    al
}

/// Alt süreci kendi süreç grubunda başlatacak şekilde ayarlar (Unix).
fn grup_ayarla(komut: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        komut.process_group(0);
    }
    #[cfg(not(unix))]
    {
        let _ = komut;
    }
}

/// Zaman aşımında yalnızca doğrudan çocuğu değil, başlattığı tüm torun süreçleri de öldürür.
fn agaci_oldur(cocuk: &mut Child) {
    let pid = cocuk.id().to_string();
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/F", "/T", "/PID", &pid])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(unix)]
    {
        let _ = Command::new("kill")
            .args(["-KILL", "--", &format!("-{pid}")])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = pid;
    }
    let _ = cocuk.kill();
    let _ = cocuk.wait();
}

/// Kullanıcının kabuğundan gelip başlangıç alıştırmalarını bozabilecek değişkenleri temizler.
fn ortami_temizle(komut: &mut Command) {
    for degisken in [
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "RUSTC_WRAPPER",
        "RUSTC_WORKSPACE_WRAPPER",
        "CARGO_TARGET_DIR",
        "CARGO_BUILD_TARGET_DIR",
    ] {
        komut.env_remove(degisken);
    }
}

fn surec_calistir(
    mut komut: Command,
    sure: Duration,
    cikti_siniri: u64,
) -> Result<HamCikti, std::io::Error> {
    grup_ayarla(&mut komut);
    let mut cocuk = komut
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;

    let out_kanal = sinirli_oku(cocuk.stdout.take(), cikti_siniri);
    let err_kanal = sinirli_oku(cocuk.stderr.take(), cikti_siniri);

    let baslangic = Instant::now();
    let mut basarili = false;
    let mut zaman_asimi = false;
    loop {
        match cocuk.try_wait()? {
            Some(durum) => {
                basarili = durum.success();
                break;
            }
            None if baslangic.elapsed() > sure => {
                agaci_oldur(&mut cocuk);
                zaman_asimi = true;
                break;
            }
            None => std::thread::sleep(Duration::from_millis(15)),
        }
    }

    // Torun süreçler boruyu açık tutsa bile süresiz bekleme: en fazla BORU_BEKLEME kadar.
    let son_tarih = Instant::now() + BORU_BEKLEME;
    let bekle = |kanal: mpsc::Receiver<(String, bool)>| {
        let kalan = son_tarih.saturating_duration_since(Instant::now());
        kanal.recv_timeout(kalan).unwrap_or_default()
    };
    let (stdout, out_tasti) = bekle(out_kanal);
    let (stderr, err_tasti) = bekle(err_kanal);
    Ok(HamCikti {
        stdout,
        stderr,
        basarili,
        zaman_asimi,
        tasti: out_tasti || err_tasti,
    })
}

/// JSON biçimindeki derleyici çıktısından hataları ayıklar.
pub fn tanilari_coz(stderr: &str) -> Vec<Tani> {
    let mut v = Vec::new();
    for satir in stderr.lines() {
        let Ok(json) = serde_json::from_str::<serde_json::Value>(satir) else {
            continue;
        };
        if json["level"] != "error" {
            continue;
        }
        let mesaj = json["message"].as_str().unwrap_or_default().to_string();
        if mesaj.starts_with("aborting due to") {
            continue;
        }
        let kod = json["code"]["code"].as_str().map(|s| s.to_string());
        let metin = json["rendered"]
            .as_str()
            .unwrap_or(&mesaj)
            .trim_end()
            .to_string();
        v.push(Tani { kod, mesaj, metin });
    }
    v
}

/// Açılışta `rustc` var mı diye bakar (en fazla 5 saniye bekler; asılı kalan shim TUI'yi kilitlemez).
pub fn rustc_kontrol() -> bool {
    let mut c = Command::new("rustc");
    c.arg("--version");
    surec_calistir(c, Duration::from_secs(5), 4096).is_ok_and(|h| h.basarili && !h.zaman_asimi)
}

pub fn derle_ve_calistir(kaynak: &str) -> Sonuc {
    let gecici = match GeciciKlasor::olustur() {
        Ok(g) => g,
        Err(e) => return Sonuc::Sistem(e),
    };
    let dizin = gecici.yol();
    if let Err(e) = std::fs::write(dizin.join("main.rs"), kaynak) {
        return Sonuc::Sistem(SistemHatasi::Dosya(e.to_string()));
    }
    let program = format!("program{}", std::env::consts::EXE_SUFFIX);

    let mut derleme_komutu = Command::new("rustc");
    ortami_temizle(&mut derleme_komutu);
    derleme_komutu
        .current_dir(dizin)
        .args([
            "main.rs",
            "--edition",
            "2024",
            "--error-format=json",
            "-A",
            "warnings",
            "-o",
        ])
        .arg(&program);

    let derleme = match surec_calistir(derleme_komutu, DERLEME_ZAMAN_ASIMI, MAKS_TANI_BAYT) {
        Ok(c) => c,
        Err(e) => return Sonuc::Sistem(SistemHatasi::RustcYok(e.to_string())),
    };
    if derleme.zaman_asimi {
        return Sonuc::Sistem(SistemHatasi::DerlemeZamanAsimi);
    }

    if !derleme.basarili {
        let tanilar = tanilari_coz(&derleme.stderr);
        if tanilar.is_empty() {
            return Sonuc::Sistem(SistemHatasi::Calistirma(derleme.stderr));
        }
        return Sonuc::Derlenmedi { tanilar };
    }

    calistir(dizin, &dizin.join(&program))
}

fn calistir(dizin: &Path, yol: &Path) -> Sonuc {
    let mut komut = Command::new(yol);
    // Öğrencinin programı proje klasöründe değil, izole geçici klasörde çalışır.
    komut.current_dir(dizin);
    let calisma = match surec_calistir(komut, CALISMA_ZAMAN_ASIMI, MAKS_CIKTI_BAYT) {
        Ok(c) => c,
        Err(e) => return Sonuc::Sistem(SistemHatasi::Calistirma(e.to_string())),
    };

    let mut cikti = calisma.stdout;
    if !calisma.stderr.trim().is_empty() {
        if !cikti.is_empty() && !cikti.ends_with('\n') {
            cikti.push('\n');
        }
        cikti.push_str(&calisma.stderr);
    }

    if calisma.zaman_asimi || !calisma.basarili {
        Sonuc::CalismaHatasi {
            cikti,
            zaman_asimi: calisma.zaman_asimi,
            tasti: calisma.tasti,
        }
    } else {
        Sonuc::Calisti {
            cikti,
            tasti: calisma.tasti,
        }
    }
}

/// Bir terminal komutunu zaman aşımı ve çıktı sınırı korumasıyla, izole bir klasörde çalıştırır.
/// Yalnızca `IZINLI_KOMUTLAR` listesindeki programlar çalıştırılabilir (`--content` ile gelen
/// dış ders paketleri dahil).
pub fn komut_calistir(komut: &str) -> Result<KomutCiktisi, SistemHatasi> {
    let mut parcalar = komut.split_whitespace();
    let ad = parcalar
        .next()
        .ok_or_else(|| SistemHatasi::Calistirma("empty command".into()))?;
    if !IZINLI_KOMUTLAR.contains(&ad) {
        return Err(SistemHatasi::Calistirma(format!(
            "command '{ad}' is not allowed"
        )));
    }
    let gecici = GeciciKlasor::olustur()?;
    let mut c = Command::new(ad);
    ortami_temizle(&mut c);
    c.current_dir(gecici.yol()).args(parcalar);
    let sonuc = surec_calistir(c, DERLEME_ZAMAN_ASIMI, MAKS_CIKTI_BAYT).map_err(|e| {
        if ad == "rustc" {
            SistemHatasi::RustcYok(e.to_string())
        } else {
            SistemHatasi::Calistirma(format!("{ad}: {e}"))
        }
    })?;
    if sonuc.zaman_asimi {
        return Err(SistemHatasi::DerlemeZamanAsimi);
    }
    let mut s = sonuc.stdout;
    s.push_str(&sonuc.stderr);
    Ok(KomutCiktisi {
        cikti: s.trim_end().to_string(),
        basarili: sonuc.basarili,
    })
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn json_hatasi_cozulur() {
        let girdi = r#"{"$message_type":"diagnostic","message":"cannot assign twice to immutable variable `x`","code":{"code":"E0384","explanation":"..."},"level":"error","spans":[],"children":[],"rendered":"error[E0384]: cannot assign twice\n"}
{"$message_type":"diagnostic","message":"aborting due to 1 previous error","code":null,"level":"error","spans":[],"children":[],"rendered":"error: aborting\n"}"#;
        let t = tanilari_coz(girdi);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].kod.as_deref(), Some("E0384"));
    }

    #[test]
    fn utf8_kesme_turkce_harfi_bolmez() {
        let mut v = "aş".as_bytes().to_vec(); // 'ş' = 2 bayt
        utf8_sinirinda_kes(&mut v, 2);
        assert_eq!(String::from_utf8(v).unwrap(), "a");
    }

    #[test]
    fn izinsiz_komut_reddedilir() {
        assert!(komut_calistir("cmd /c echo merhaba").is_err());
        assert!(komut_calistir("powershell -c dir").is_err());
    }

    #[test]
    fn gercek_derleyici_e0384_verir() {
        let kod = "fn main() {\n    let x = 5;\n    x = 6;\n    println!(\"{x}\");\n}\n";
        match derle_ve_calistir(kod) {
            Sonuc::Derlenmedi { tanilar } => assert_eq!(tanilar[0].kod.as_deref(), Some("E0384")),
            diger => panic!("beklenmeyen sonuç: {diger:?}"),
        }
    }

    #[test]
    fn ogrenci_programi_proje_klasorunde_degil_izole_klasorde_calisir() {
        let kod = "fn main() { println!(\"{}\", std::env::current_dir().unwrap().display()); }\n";
        match derle_ve_calistir(kod) {
            Sonuc::Calisti { cikti, .. } => {
                assert!(
                    cikti.contains("rust-ogrenme-calisma"),
                    "çalışma dizini izole değil: {cikti}"
                );
            }
            diger => panic!("beklenmeyen sonuç: {diger:?}"),
        }
    }

    #[test]
    fn buyuk_cikti_boru_kilidine_yol_acmadan_sinirlanir() {
        let kod = "fn main() { for _ in 0..5000 { println!(\"0123456789012345678901234567890123456789\"); } }\n";
        match derle_ve_calistir(kod) {
            Sonuc::Calisti { cikti, tasti } => {
                assert!(tasti);
                assert!(cikti.len() < 70_000);
            }
            diger => panic!("beklenmeyen sonuç: {diger:?}"),
        }
    }

    #[test]
    fn sonsuz_dongu_zaman_asimiyla_durdurulur() {
        let kod = "fn main() { loop {} }\n";
        let bas = Instant::now();
        match derle_ve_calistir(kod) {
            Sonuc::CalismaHatasi { zaman_asimi, .. } => assert!(zaman_asimi),
            diger => panic!("beklenmeyen sonuç: {diger:?}"),
        }
        assert!(bas.elapsed() < Duration::from_secs(25));
    }

    #[test]
    fn dogru_cikti_basip_panikleyen_program_calisma_hatasi_doner() {
        let kod = "fn main() { println!(\"Merhaba, Rust!\"); panic!(\"patla\"); }\n";
        match derle_ve_calistir(kod) {
            Sonuc::CalismaHatasi { zaman_asimi, .. } => assert!(!zaman_asimi),
            diger => panic!("Panikleyen kod Calisti donmemeliydi: {diger:?}"),
        }
    }
}
