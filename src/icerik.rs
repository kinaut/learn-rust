//! İçerik katmanı: Tüm metinler (dersler, sözlük, hata rehberi, arayüz yazıları)
//! koddan ayrı olarak `locales/<dil>/` klasöründe durur.
//!
//! Varsayılan olarak bu klasör derleme sırasında programın içine gömülür, böylece
//! `cargo install` ile kuran biri ekstra dosya taşımak zorunda kalmaz.
//! İçerik yazarları ise `--content <dizin>` bayrağıyla dosyaları diskten canlı okuyabilir.

use include_dir::{Dir, include_dir};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

static GOMULU: Dir = include_dir!("$CARGO_MANIFEST_DIR/locales");

/// Dil kodunun yol geçişi (path traversal) içermediğini doğrular.
pub fn gecerli_dil_kodu_mu(kod: &str) -> bool {
    !kod.is_empty()
        && kod.len() <= 16
        && kod
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

// ---------------------------------------------------------------------------
// Veri tipleri (TOML dosyalarının birebir karşılığı)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct Ders {
    /// Dosya adından türetilen kararlı kimlik (örn. "bilgisayar", "sahiplik")
    #[serde(skip)]
    pub kimlik: String,
    pub baslik: String,
    #[serde(default)]
    pub ara_ders: bool,
    #[serde(rename = "adim")]
    pub adimlar: Vec<Adim>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "tur", rename_all = "lowercase")]
pub enum Adim {
    /// Sadece okunur; [Enter] ile geçilir.
    Anlatim { baslik: String, metin: String },
    /// Çoktan seçmeli soru. Yanlış her seçenek için "neden yanlış" açıklaması verilebilir.
    Secim {
        baslik: String,
        soru: String,
        secenekler: Vec<String>,
        /// 1'den başlayan doğru seçenek numarası
        dogru: usize,
        aciklama: String,
        #[serde(default)]
        yanlis: HashMap<String, String>,
    },
    /// Gerçek bir terminal komutu yazdırılır; sadece `kabul` listesindekiler çalıştırılır.
    Komut {
        baslik: String,
        gorev: String,
        kabul: Vec<String>,
        #[serde(default)]
        basari: String,
        #[serde(default)]
        yanlis_neden: String,
        #[serde(default)]
        yanlis_cozum: String,
    },
    /// Kod yazma/tamamlama. `kod` içinde `>>` ile başlayan satırlar düzenlenebilir.
    Kod {
        baslik: String,
        gorev: String,
        kod: String,
        #[serde(default)]
        beklenen_cikti: Option<String>,
        #[serde(default)]
        alternatif_ciktilar: Vec<String>,
        /// Doğruysa, kodda birden fazla hata olsa bile kafa karıştırmamak için
        /// her seferinde yalnızca sıradaki TEK hatayı gösterir ("Hata Avı" modu).
        #[serde(default)]
        tek_hata_modu: bool,
        #[serde(default)]
        basari: String,
        #[serde(default)]
        hata: Vec<HataRehberi>,
        #[serde(default)]
        cikti_neden: Option<String>,
        #[serde(default)]
        cikti_cozum: Option<String>,
    },
}

impl Adim {
    pub fn baslik(&self) -> &str {
        match self {
            Adim::Anlatim { baslik, .. }
            | Adim::Secim { baslik, .. }
            | Adim::Komut { baslik, .. }
            | Adim::Kod { baslik, .. } => baslik,
        }
    }
}

/// Bir hatanın iki aşamalı açıklaması: önce `neden`, sonra `cozum`.
#[derive(Debug, Deserialize, Clone)]
pub struct HataRehberi {
    #[serde(default)]
    pub kod: Option<String>,
    #[serde(default)]
    pub desen: Option<String>,
    pub neden: String,
    pub cozum: String,
}

#[derive(Debug, Deserialize)]
struct HataDosyasi {
    #[serde(default)]
    hata: Vec<HataRehberi>,
}

#[derive(Debug, Deserialize)]
pub struct Terim {
    pub ad: String,
    #[serde(default)]
    pub diger: Vec<String>,
    pub ozet: String,
    #[serde(default)]
    pub ders: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SozlukDosyasi {
    #[serde(default)]
    terim: Vec<Terim>,
}

/// Bir dilin tüm içeriği.
pub struct Icerik {
    pub ui: HashMap<String, String>,
    pub dersler: Vec<Ders>,
    pub genel_hatalar: Vec<HataRehberi>,
    pub sozluk: Vec<Terim>,
}

impl Icerik {
    /// Arayüz metni getirir. Anahtar bulunamazsa anahtarın kendisini döndürür.
    pub fn ui<'a>(&'a self, anahtar: &'a str) -> &'a str {
        self.ui.get(anahtar).map(|s| s.as_str()).unwrap_or(anahtar)
    }
}

// ---------------------------------------------------------------------------
// Yükleme ve Şema Doğrulaması (CLI hata mesajları dil bağımsız İngilizcedir)
// ---------------------------------------------------------------------------

pub enum Kaynak {
    Gomulu,
    Dizin(PathBuf),
}

impl Kaynak {
    fn oku(&self, yol: &str) -> Result<String, String> {
        match self {
            Kaynak::Gomulu => {
                let d = GOMULU
                    .get_file(yol)
                    .ok_or_else(|| format!("embedded file not found: {yol}"))?;
                d.contents_utf8()
                    .map(|s| s.to_string())
                    .ok_or_else(|| format!("embedded file is not valid UTF-8: {yol}"))
            }
            Kaynak::Dizin(kok) => std::fs::read_to_string(kok.join(yol))
                .map_err(|e| format!("failed to read {}: {e}", kok.join(yol).display())),
        }
    }

    fn istege_bagli_oku(&self, yol: &str) -> Result<Option<String>, String> {
        match self {
            Kaynak::Gomulu => match GOMULU.get_file(yol) {
                None => Ok(None),
                Some(d) => d
                    .contents_utf8()
                    .map(|s| Some(s.to_string()))
                    .ok_or_else(|| format!("embedded file is not valid UTF-8: {yol}")),
            },
            Kaynak::Dizin(kok) => {
                let p = kok.join(yol);
                match std::fs::read_to_string(&p) {
                    Ok(m) => Ok(Some(m)),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                    Err(e) => Err(format!("failed to read {}: {e}", p.display())),
                }
            }
        }
    }

    fn ders_dosyalari(&self, dil: &str) -> Result<Vec<(String, String)>, String> {
        let klasor = format!("{dil}/dersler");
        let mut dosyalar = Vec::new();
        match self {
            Kaynak::Gomulu => {
                let d = GOMULU
                    .get_dir(&klasor)
                    .ok_or_else(|| format!("embedded directory not found: {klasor}"))?;
                for f in d.files() {
                    let ad = f.path().to_string_lossy().replace('\\', "/");
                    if ad.ends_with(".toml") {
                        let metin = f
                            .contents_utf8()
                            .ok_or_else(|| format!("embedded file is not valid UTF-8: {ad}"))?
                            .to_string();
                        dosyalar.push((ad, metin));
                    }
                }
            }
            Kaynak::Dizin(kok) => {
                let yol = kok.join(&klasor);
                let okuyucu = std::fs::read_dir(&yol)
                    .map_err(|e| format!("failed to read directory {}: {e}", yol.display()))?;
                for giris in okuyucu.flatten() {
                    let p = giris.path();
                    if p.extension().is_some_and(|e| e == "toml") {
                        let metin = std::fs::read_to_string(&p)
                            .map_err(|e| format!("failed to read {}: {e}", p.display()))?;
                        dosyalar.push((p.to_string_lossy().to_string(), metin));
                    }
                }
            }
        }
        dosyalar.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(dosyalar)
    }

    pub fn diller(&self) -> Vec<String> {
        let mut v: Vec<String> = match self {
            Kaynak::Gomulu => GOMULU
                .dirs()
                .map(|d| d.path().to_string_lossy().to_string())
                .collect(),
            Kaynak::Dizin(kok) => std::fs::read_dir(kok)
                .map(|r| {
                    r.flatten()
                        .filter(|g| g.path().is_dir())
                        .map(|g| g.file_name().to_string_lossy().to_string())
                        .collect()
                })
                .unwrap_or_default(),
        };
        v.sort();
        v
    }
}

fn coz<T: for<'de> Deserialize<'de>>(ad: &str, metin: &str) -> Result<T, String> {
    toml::from_str(metin).map_err(|e| format!("TOML parse error in {ad}:\n{e}"))
}

/// `"tr/dersler/09_sahiplik.toml"` -> `"sahiplik"` (sayı önekinden bağımsız kararlı kimlik)
fn dosya_kimligi_cikar(yol: &str) -> String {
    let dosya_adi = yol
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(yol)
        .trim_end_matches(".toml");
    match dosya_adi.split_once('_') {
        Some((on, arka)) if on.chars().all(|c| c.is_ascii_digit()) && !arka.is_empty() => {
            arka.to_string()
        }
        _ => dosya_adi.to_string(),
    }
}

fn hata_rehberlerini_dogrula(ad: &str, rehberler: &[HataRehberi]) -> Result<(), String> {
    for (i, r) in rehberler.iter().enumerate() {
        if r.kod.is_none() && r.desen.is_none() {
            return Err(format!(
                "{ad}: error guide #{} must define 'kod' or 'desen'",
                i + 1
            ));
        }
    }
    Ok(())
}

fn dersi_dogrula(ad: &str, ders: &Ders) -> Result<(), String> {
    if ders.baslik.trim().is_empty() {
        return Err(format!("{ad}: lesson 'baslik' cannot be empty"));
    }
    if ders.adimlar.is_empty() {
        return Err(format!("{ad}: lesson has no steps"));
    }
    for (i, adim) in ders.adimlar.iter().enumerate() {
        let no = i + 1;
        match adim {
            Adim::Anlatim { metin, .. } => {
                if metin.trim().is_empty() {
                    return Err(format!("{ad} (step {no}): 'metin' cannot be empty"));
                }
            }
            Adim::Secim {
                soru,
                secenekler,
                dogru,
                ..
            } => {
                if soru.trim().is_empty() {
                    return Err(format!("{ad} (step {no}): 'soru' cannot be empty"));
                }
                if secenekler.is_empty() {
                    return Err(format!("{ad} (step {no}): 'secenekler' cannot be empty"));
                }
                if secenekler.len() > 9 {
                    return Err(format!(
                        "{ad} (step {no}): 'secenekler' supports at most 9 options"
                    ));
                }
                if *dogru == 0 || *dogru > secenekler.len() {
                    return Err(format!(
                        "{ad} (step {no}): 'dogru' ({dogru}) must be between 1 and {}",
                        secenekler.len()
                    ));
                }
            }
            Adim::Komut { kabul, .. } => {
                if kabul.is_empty() {
                    return Err(format!("{ad} (step {no}): 'kabul' list cannot be empty"));
                }
                for k in kabul {
                    let norm = k.split_whitespace().collect::<Vec<_>>().join(" ");
                    if norm.is_empty() || norm != *k {
                        return Err(format!(
                            "{ad} (step {no}): 'kabul' entry '{k}' must be non-empty and single-spaced"
                        ));
                    }
                    let program = norm.split_whitespace().next().unwrap_or("");
                    if !matches!(program, "rustc" | "cargo") {
                        return Err(format!(
                            "{ad} (step {no}): 'kabul' command '{program}' is not in allowed list (rustc, cargo)"
                        ));
                    }
                }
            }
            Adim::Kod {
                kod,
                beklenen_cikti,
                alternatif_ciktilar,
                hata,
                ..
            } => {
                if !kod
                    .lines()
                    .any(|s| s.trim_end_matches('\r').starts_with(">>"))
                {
                    return Err(format!(
                        "{ad} (step {no}): 'kod' must contain at least one editable '>>' line"
                    ));
                }
                if let Some(b) = beklenen_cikti
                    && b.trim().is_empty()
                {
                    return Err(format!(
                        "{ad} (step {no}): 'beklenen_cikti' cannot be blank"
                    ));
                }
                if alternatif_ciktilar.iter().any(|a| a.trim().is_empty()) {
                    return Err(format!(
                        "{ad} (step {no}): 'alternatif_ciktilar' cannot contain blank entries"
                    ));
                }
                hata_rehberlerini_dogrula(&format!("{ad} (step {no})"), hata)?;
            }
        }
    }
    Ok(())
}

pub fn yukle(kaynak: &Kaynak, dil: &str) -> Result<Icerik, String> {
    if !gecerli_dil_kodu_mu(dil) {
        return Err(format!("invalid language code '{dil}'"));
    }

    let ui_yolu = format!("{dil}/ui.toml");
    let ui: HashMap<String, String> = coz(&ui_yolu, &kaynak.oku(&ui_yolu)?)?;

    let hata_yolu = format!("{dil}/hatalar.toml");
    let hatalar: HataDosyasi = match kaynak.istege_bagli_oku(&hata_yolu)? {
        Some(m) => {
            let h: HataDosyasi = coz(&hata_yolu, &m)?;
            hata_rehberlerini_dogrula(&hata_yolu, &h.hata)?;
            h
        }
        None => HataDosyasi { hata: vec![] },
    };

    let sozluk_yolu = format!("{dil}/sozluk.toml");
    let sozluk: SozlukDosyasi = match kaynak.istege_bagli_oku(&sozluk_yolu)? {
        Some(m) => coz(&sozluk_yolu, &m)?,
        None => SozlukDosyasi { terim: vec![] },
    };

    let mut dersler = Vec::new();
    let mut gorulen_kimlikler = HashSet::new();
    for (ad, metin) in kaynak.ders_dosyalari(dil)? {
        let mut ders: Ders = coz(&ad, &metin)?;
        ders.kimlik = dosya_kimligi_cikar(&ad);
        if !gorulen_kimlikler.insert(ders.kimlik.clone()) {
            return Err(format!(
                "{ad}: duplicate lesson id '{}' (rename file suffix)",
                ders.kimlik
            ));
        }
        dersi_dogrula(&ad, &ders)?;
        dersler.push(ders);
    }
    if dersler.is_empty() {
        return Err(format!("no lessons found for language '{dil}'"));
    }

    Ok(Icerik {
        ui,
        dersler,
        genel_hatalar: hatalar.hata,
        sozluk: sozluk.terim,
    })
}
