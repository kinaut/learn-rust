//! Uygulamanın durumu ve klavye/yapıştırma olaylarının yönetimi.

use std::cell::Cell;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::arama;
use crate::derleyici::{self, SistemHatasi, Sonuc};
use crate::hata;
use crate::icerik::{Adim, Icerik};
use crate::ilerleme;
use crate::kuyruk::{EklemeSonucu, Kuyruk, Tur};

const MAKS_YAPISTIR_ARAMA: usize = 128;
const MAKS_YAPISTIR_KOD: usize = 4096;

// ---------------------------------------------------------------------------
// Kod editörü
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct KodSatiri {
    pub metin: Vec<char>,
    pub duzenlenebilir: bool,
}

/// Ders dosyasındaki `kod` metnini satırlara böler. `>>` ile başlayanlar kullanıcıya aittir.
pub fn kodu_ayristir(kod: &str) -> Vec<KodSatiri> {
    let kod = kod.trim_matches('\n');
    kod.lines()
        .map(|s| {
            let s = s.trim_end_matches('\r');
            if let Some(geri) = s.strip_prefix(">>") {
                let ilk = if geri.is_empty() { "    " } else { geri };
                KodSatiri {
                    metin: ilk.chars().collect(),
                    duzenlenebilir: true,
                }
            } else {
                KodSatiri {
                    metin: s.chars().collect(),
                    duzenlenebilir: false,
                }
            }
        })
        .collect()
}

fn tusu_normallestir(mut t: KeyEvent) -> KeyEvent {
    t.code = match t.code {
        KeyCode::Char('\t') | KeyCode::BackTab => KeyCode::Tab,
        KeyCode::Char('\r') | KeyCode::Char('\n') => KeyCode::Enter,
        KeyCode::Char('\x08') | KeyCode::Char('\x7f') => KeyCode::Backspace,
        diger => diger,
    };
    t
}

// ---------------------------------------------------------------------------
// Adım durumları
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub enum KodSonucu {
    Derleniyor,
    Basarili {
        cikti: String,
        esnek_not: Option<String>,
    },
    /// Derlendi ama çıktı beklenen değil veya çalışma zamanında panikledi/zaman aşımına uğradı
    CiktiYanlis {
        cikti: String,
        beklenen: String,
        neden: String,
        cozum: String,
    },
    /// Derleyici hatası: orijinal İngilizce metin + iki aşamalı açıklama
    Hata {
        ham: String,
        neden: String,
        cozum: String,
    },
    Sistem(String),
}

#[derive(Debug, Clone)]
pub enum KomutSonucu {
    Basarili { cikti: String },
    Yanlis,
    Sistem(String),
}

pub enum AdimDurumu {
    Okuma,
    Secim {
        secili: usize,
        geri_bildirim: Option<(bool, String)>,
    },
    Komut {
        girdi: Vec<char>,
        imlec: usize,
        sonuc: Option<KomutSonucu>,
        cozum_acik: bool,
    },
    Kod {
        satirlar: Vec<KodSatiri>,
        aktif_satir: usize,
        imlec: usize,
        kod_kaydir_farki: i16,
        sonuc: Option<KodSonucu>,
        cozum_acik: bool,
    },
}

pub struct AramaDurumu {
    pub metin: Vec<char>,
    pub imlec: usize,
    pub sonuclar: Vec<usize>,
    pub secili: usize,
}

pub struct App {
    pub icerik: Icerik,
    pub kuyruk: Kuyruk,
    pub durum: AdimDurumu,
    pub arama: Option<AramaDurumu>,
    /// `Ctrl+L` ile açılan TUI içi ders seçici (seçili ders indeksi)
    pub ders_secici: Option<usize>,
    pub bildirim: Option<String>,
    pub kaydirma: u16,
    /// Son çizimde hesaplanan dikey kaydırma tavanı (overscroll / ölü tuş engeli)
    pub son_maks_kaydirma: Cell<u16>,
    pub derleme_bekliyor: bool,
    pub cikis: bool,
}

pub enum Gorunum<'a> {
    Adim(&'a Adim),
    Tekrar {
        ad: &'a str,
        ozet: &'a str,
        ders: Option<&'a str>,
    },
}

impl App {
    pub fn yeni(icerik: Icerik, baslangic_dersi: Option<usize>, kayitli: Option<Kuyruk>) -> Self {
        let ders_bilgisi: Vec<(String, usize)> = icerik
            .dersler
            .iter()
            .map(|d| (d.kimlik.clone(), d.adimlar.len()))
            .collect();
        let sozluk_boyutu = icerik.sozluk.len();
        let mut kuyruk = match kayitli {
            Some(eski) => Kuyruk::geri_yukle(eski, &ders_bilgisi, sozluk_boyutu),
            None => Kuyruk::yeni_kimlikli(&ders_bilgisi),
        };
        if let Some(hedef) = baslangic_dersi {
            kuyruk.derse_git(hedef.min(icerik.dersler.len().saturating_sub(1)));
        }
        if kuyruk.konum >= kuyruk.ogeler.len() {
            kuyruk.konum = 0;
        }
        let mut app = App {
            icerik,
            kuyruk,
            durum: AdimDurumu::Okuma,
            arama: None,
            ders_secici: None,
            bildirim: None,
            kaydirma: 0,
            son_maks_kaydirma: Cell::new(0),
            derleme_bekliyor: false,
            cikis: false,
        };
        app.durumu_hazirla();
        app
    }

    pub fn rustc_kontrol_uyarisi(&mut self) {
        if !derleyici::rustc_kontrol() {
            self.bildirim = Some(self.icerik.ui("rustc_acilis_uyarisi").to_string());
        }
    }

    fn sistem_mesaji(&self, h: &SistemHatasi) -> String {
        match h {
            SistemHatasi::RustcYok(d) => self.icerik.ui("sistem_rustc_yok").replace("{detay}", d),
            SistemHatasi::DerlemeZamanAsimi => {
                self.icerik.ui("sistem_derleme_zaman_asimi").to_string()
            }
            SistemHatasi::Dosya(d) => self.icerik.ui("sistem_dosya_hatasi").replace("{detay}", d),
            SistemHatasi::Calistirma(d) => self
                .icerik
                .ui("sistem_calistirma_hatasi")
                .replace("{detay}", d),
        }
    }

    pub fn gorunum(&self) -> Gorunum<'_> {
        match self.kuyruk.simdiki().tur {
            Tur::Adim { ders, adim } => Gorunum::Adim(&self.icerik.dersler[ders].adimlar[adim]),
            Tur::Tekrar { terim, .. } => {
                let t = &self.icerik.sozluk[terim];
                Gorunum::Tekrar {
                    ad: &t.ad,
                    ozet: &t.ozet,
                    ders: t.ders.as_deref(),
                }
            }
        }
    }

    fn durumu_hazirla(&mut self) {
        self.kaydirma = 0;
        self.son_maks_kaydirma.set(0);
        self.durum = match self.gorunum() {
            Gorunum::Tekrar { .. } | Gorunum::Adim(Adim::Anlatim { .. }) => AdimDurumu::Okuma,
            Gorunum::Adim(Adim::Secim { .. }) => AdimDurumu::Secim {
                secili: 0,
                geri_bildirim: None,
            },
            Gorunum::Adim(Adim::Komut { .. }) => AdimDurumu::Komut {
                girdi: Vec::new(),
                imlec: 0,
                sonuc: None,
                cozum_acik: false,
            },
            Gorunum::Adim(Adim::Kod { kod, .. }) => {
                let satirlar = kodu_ayristir(kod);
                let imlec = satirlar
                    .iter()
                    .find(|s| s.duzenlenebilir)
                    .map(|s| s.metin.len())
                    .unwrap_or(0);
                AdimDurumu::Kod {
                    satirlar,
                    aktif_satir: 0,
                    imlec,
                    kod_kaydir_farki: 0,
                    sonuc: None,
                    cozum_acik: false,
                }
            }
        };
    }

    fn kaydirma_ekle(&mut self, artis: u16) {
        let tavan = self.son_maks_kaydirma.get();
        if tavan == 0 {
            self.kaydirma = self.kaydirma.saturating_add(artis).min(200);
        } else {
            self.kaydirma = self.kaydirma.saturating_add(artis).min(tavan);
        }
    }

    fn ileri(&mut self) {
        if self.kuyruk.ileri() {
            self.durumu_hazirla();
        } else {
            self.bildirim = Some(self.icerik.ui("bitis").to_string());
        }
    }

    fn geri(&mut self) {
        if self.kuyruk.geri() {
            self.durumu_hazirla();
        }
    }

    pub fn yazi_modunda(&self) -> bool {
        matches!(
            self.durum,
            AdimDurumu::Komut { .. } | AdimDurumu::Kod { .. }
        )
    }

    /// Panodan yapıştırılan metni (`Event::Paste`) Enter tetiklemeden güvenli biçimde ekler.
    pub fn yapistir(&mut self, ham: &str) {
        let norm = ham
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\t', "    ");
        let norm = norm.trim_end_matches('\n');
        if norm.is_empty() {
            return;
        }

        if let Some(a) = &mut self.arama {
            let temiz: Vec<char> = norm
                .chars()
                .map(|c| if c == '\n' { ' ' } else { c })
                .filter(|c| !c.is_control())
                .take(MAKS_YAPISTIR_ARAMA.saturating_sub(a.metin.len()))
                .collect();
            if temiz.is_empty() {
                return;
            }
            let pos = a.imlec.min(a.metin.len());
            let ek_uz = temiz.len();
            a.metin.splice(pos..pos, temiz);
            a.imlec = pos + ek_uz;
            a.sonuclar = arama::ara(&self.icerik.sozluk, &a.metin.iter().collect::<String>());
            a.secili = 0;
            return;
        }
        if self.ders_secici.is_some() {
            return;
        }
        match &mut self.durum {
            AdimDurumu::Komut {
                girdi,
                imlec,
                sonuc,
                ..
            } => {
                let temiz: Vec<char> = norm
                    .chars()
                    .map(|c| if c == '\n' { ' ' } else { c })
                    .filter(|c| !c.is_control())
                    .take(MAKS_YAPISTIR_KOD.saturating_sub(girdi.len()))
                    .collect();
                if temiz.is_empty() {
                    return;
                }
                let pos = (*imlec).min(girdi.len());
                let ek_uz = temiz.len();
                girdi.splice(pos..pos, temiz);
                *imlec = pos + ek_uz;
                if matches!(sonuc, Some(KomutSonucu::Basarili { .. })) {
                    *sonuc = None;
                }
            }
            AdimDurumu::Kod {
                satirlar,
                aktif_satir,
                imlec,
                kod_kaydir_farki,
                sonuc,
                ..
            } => {
                let duzenlenebilirler: Vec<usize> = satirlar
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.duzenlenebilir)
                    .map(|(i, _)| i)
                    .collect();
                if duzenlenebilirler.is_empty() {
                    return;
                }
                *kod_kaydir_farki = 0;

                let parcalar: Vec<&str> = norm.split('\n').collect();
                let kalan_satir = duzenlenebilirler.len().saturating_sub(*aktif_satir);
                if parcalar.len() > 1 && kalan_satir >= parcalar.len() {
                    for (k, parca) in parcalar.iter().enumerate() {
                        let idx = duzenlenebilirler[*aktif_satir + k];
                        let temiz: Vec<char> = parca
                            .chars()
                            .filter(|c| !c.is_control())
                            .take(MAKS_YAPISTIR_KOD)
                            .collect();
                        if k == 0 {
                            let hedef = &mut satirlar[idx].metin;
                            let pos = (*imlec).min(hedef.len());
                            hedef.splice(pos..pos, temiz);
                        } else {
                            satirlar[idx].metin = temiz;
                        }
                    }
                    *aktif_satir += parcalar.len() - 1;
                    *imlec = satirlar[duzenlenebilirler[*aktif_satir]].metin.len();
                } else if let Some(&satir_idx) = duzenlenebilirler.get(*aktif_satir) {
                    let hedef = &mut satirlar[satir_idx].metin;
                    let temiz: Vec<char> = norm
                        .chars()
                        .map(|c| if c == '\n' { ' ' } else { c })
                        .filter(|c| !c.is_control())
                        .take(MAKS_YAPISTIR_KOD.saturating_sub(hedef.len()))
                        .collect();
                    if temiz.is_empty() {
                        return;
                    }
                    let pos = (*imlec).min(hedef.len());
                    let ek_uz = temiz.len();
                    hedef.splice(pos..pos, temiz);
                    *imlec = pos + ek_uz;
                }
                if matches!(sonuc, Some(KodSonucu::Basarili { .. })) {
                    *sonuc = None;
                }
            }
            _ => {}
        }
    }

    fn kodu_disa_aktar(&mut self) {
        let AdimDurumu::Kod { satirlar, .. } = &self.durum else {
            return;
        };
        let (ders_no, adim_no) = match self.kuyruk.simdiki().tur {
            Tur::Adim { ders, adim } => (ders, adim + 1),
            Tur::Tekrar { ders, .. } => (ders, 0),
        };
        let temiz_kimlik: String = self.icerik.dersler[ders_no]
            .kimlik
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let dosya_adi = format!("ders_{ders_no:02}_adim_{adim_no:02}_{temiz_kimlik}.rs");
        let mut kaynak: String = satirlar
            .iter()
            .map(|s| s.metin.iter().collect::<String>())
            .collect::<Vec<_>>()
            .join("\n");
        kaynak.push('\n');

        let birincil = std::path::PathBuf::from("kaydedilen_kodlar");
        let yedek = ilerleme::uygulama_veri_dizini().join("kaydedilen_kodlar");

        let yaz = |klasor: &std::path::Path| -> std::io::Result<std::path::PathBuf> {
            std::fs::create_dir_all(klasor)?;
            let dosya = klasor.join(&dosya_adi);
            std::fs::write(&dosya, &kaynak)?;
            Ok(dosya)
        };

        match yaz(&birincil).or_else(|_| yaz(&yedek)) {
            Ok(dosya) => {
                self.bildirim = Some(
                    self.icerik
                        .ui("kod_kaydedildi")
                        .replace("{yol}", &dosya.display().to_string()),
                );
            }
            Err(e) => {
                self.bildirim = Some(
                    self.icerik
                        .ui("kod_kayit_hatasi")
                        .replace("{hata}", &e.to_string()),
                );
            }
        }
    }

    // -----------------------------------------------------------------------
    // Klavye
    // -----------------------------------------------------------------------

    pub fn tus(&mut self, ham_tus: KeyEvent) {
        let t = tusu_normallestir(ham_tus);
        let ctrl = t.modifiers.contains(KeyModifiers::CONTROL);
        let alt = t.modifiers.contains(KeyModifiers::ALT);
        // Windows Türkçe Q/F klavyede `AltGr` tuşu `CONTROL | ALT` birlikte gönderir.
        // Kısayolların `AltGr` sembolleriyle ({ } [ ] | \) çakışmaması için `ctrl_yalniz` kullanılır.
        let ctrl_yalniz = ctrl && !alt;

        if ctrl_yalniz
            && matches!(
                t.code,
                KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Char('c') | KeyCode::Char('C')
            )
        {
            self.cikis = true;
            return;
        }
        if self.arama.is_some() {
            self.arama_tusu(t);
            return;
        }
        if self.ders_secici.is_some() {
            self.ders_secici_tusu(t);
            return;
        }
        if ctrl_yalniz && matches!(t.code, KeyCode::Char('f') | KeyCode::Char('F')) {
            self.arama_ac();
            return;
        }
        if ctrl_yalniz && matches!(t.code, KeyCode::Char('l') | KeyCode::Char('L')) {
            self.ders_secici = Some(self.kuyruk.simdiki_ders());
            return;
        }
        if ctrl_yalniz && matches!(t.code, KeyCode::Char('s') | KeyCode::Char('S')) {
            self.kodu_disa_aktar();
            return;
        }
        if (ctrl_yalniz && matches!(t.code, KeyCode::Char('b') | KeyCode::Char('B')))
            || (alt && !ctrl && t.code == KeyCode::Left)
        {
            self.bildirim = None;
            self.geri();
            return;
        }
        if ctrl_yalniz
            && matches!(t.code, KeyCode::Char('r') | KeyCode::Char('R'))
            && self.yazi_modunda()
        {
            self.durumu_hazirla();
            self.bildirim = Some(self.icerik.ui("kod_sifirlandi").to_string());
            return;
        }
        match t.code {
            KeyCode::PageDown => {
                self.kaydirma_ekle(5);
                return;
            }
            KeyCode::PageUp => {
                self.kaydirma = self.kaydirma.saturating_sub(5);
                return;
            }
            KeyCode::Down if ctrl_yalniz => {
                self.kaydirma_ekle(2);
                return;
            }
            KeyCode::Up if ctrl_yalniz => {
                self.kaydirma = self.kaydirma.saturating_sub(2);
                return;
            }
            _ => {}
        }
        if !self.yazi_modunda() {
            match t.code {
                KeyCode::Char('/') => return self.arama_ac(),
                KeyCode::Char('q') | KeyCode::Char('Q') => {
                    self.cikis = true;
                    return;
                }
                _ => {}
            }
        }
        self.bildirim = None;

        match &mut self.durum {
            AdimDurumu::Okuma => match t.code {
                KeyCode::Enter | KeyCode::Right | KeyCode::Char(' ') => {
                    self.kuyruk.simdiki_tamamla();
                    self.ileri();
                }
                KeyCode::Left | KeyCode::Backspace => self.geri(),
                KeyCode::Down => self.kaydirma_ekle(1),
                KeyCode::Up => self.kaydirma = self.kaydirma.saturating_sub(1),
                _ => {}
            },
            AdimDurumu::Secim { .. } => self.secim_tusu(t),
            AdimDurumu::Komut { .. } => self.komut_tusu(t),
            AdimDurumu::Kod { .. } => self.kod_tusu(t),
        }
    }

    fn ders_secici_tusu(&mut self, t: KeyEvent) {
        let ctrl_yalniz =
            t.modifiers.contains(KeyModifiers::CONTROL) && !t.modifiers.contains(KeyModifiers::ALT);
        if ctrl_yalniz && matches!(t.code, KeyCode::Char('l') | KeyCode::Char('L')) {
            self.ders_secici = None;
            return;
        }
        let Some(secili) = &mut self.ders_secici else {
            return;
        };
        let maks = self.icerik.dersler.len().saturating_sub(1);
        match t.code {
            KeyCode::Esc => self.ders_secici = None,
            KeyCode::Up => *secili = secili.saturating_sub(1),
            KeyCode::Down => *secili = (*secili + 1).min(maks),
            KeyCode::PageUp => *secili = secili.saturating_sub(5),
            KeyCode::PageDown => *secili = (*secili + 5).min(maks),
            KeyCode::Home => *secili = 0,
            KeyCode::End => *secili = maks,
            KeyCode::Enter => {
                let hedef = *secili;
                self.ders_secici = None;
                self.kuyruk.derse_git(hedef);
                self.durumu_hazirla();
            }
            _ => {}
        }
    }

    fn secim_tusu(&mut self, t: KeyEvent) {
        let Gorunum::Adim(Adim::Secim {
            secenekler,
            dogru,
            aciklama,
            yanlis,
            ..
        }) = self.gorunum()
        else {
            return;
        };
        let n = secenekler.len();
        if n == 0 {
            return;
        }
        let dogru = *dogru;
        let aciklama = aciklama.clone();
        let yanlis = yanlis.clone();
        let AdimDurumu::Secim {
            secili,
            geri_bildirim,
        } = &mut self.durum
        else {
            return;
        };

        let dogru_verildi = matches!(geri_bildirim, Some((true, _)));
        let mut cevapla = None;
        match t.code {
            KeyCode::Up => *secili = secili.saturating_sub(1),
            KeyCode::Down => *secili = (*secili + 1).min(n - 1),
            KeyCode::Char(c) if c.is_ascii_digit() => {
                let k = c.to_digit(10).unwrap() as usize;
                if k >= 1 && k <= n {
                    *secili = k - 1;
                    cevapla = Some(k - 1);
                }
            }
            KeyCode::Enter => {
                if dogru_verildi {
                    self.kuyruk.simdiki_tamamla();
                    return self.ileri();
                }
                cevapla = Some(*secili);
            }
            KeyCode::Left | KeyCode::Backspace => return self.geri(),
            _ => {}
        }
        if let Some(i) = cevapla {
            if i + 1 == dogru {
                *geri_bildirim = Some((true, aciklama));
                self.kuyruk.simdiki_tamamla();
            } else {
                let metin = yanlis
                    .get(&(i + 1).to_string())
                    .cloned()
                    .unwrap_or_default();
                *geri_bildirim = Some((false, metin));
            }
        }
    }

    fn komut_tusu(&mut self, t: KeyEvent) {
        let Gorunum::Adim(Adim::Komut { kabul, .. }) = self.gorunum() else {
            return;
        };
        let kabul = kabul.clone();
        let once_calistir_mesaji = self.icerik.ui("tab_once_calistir").to_string();
        let mut calistirilacak_komut: Option<String> = None;
        let mut asagi_kaydir = false;

        if let AdimDurumu::Komut {
            girdi,
            imlec,
            sonuc,
            cozum_acik,
        } = &mut self.durum
        {
            let basarili = matches!(sonuc, Some(KomutSonucu::Basarili { .. }));
            match t.code {
                KeyCode::Enter if basarili => {
                    self.kuyruk.simdiki_tamamla();
                    self.ileri();
                    return;
                }
                KeyCode::Enter => {
                    let yazilan: String = girdi.iter().collect();
                    let sade = istem_onekini_temizle(&yazilan);
                    if let Some(eslesen) = kabul.iter().find(|k| komut_eslesir_mi(k, &sade)) {
                        calistirilacak_komut = Some(eslesen.clone());
                    } else {
                        *sonuc = Some(KomutSonucu::Yanlis);
                        *cozum_acik = false;
                    }
                    self.kaydirma = 0;
                }
                KeyCode::Tab | KeyCode::F(2) => {
                    if matches!(sonuc, Some(KomutSonucu::Yanlis)) {
                        *cozum_acik = !*cozum_acik;
                        self.kaydirma = 0;
                    } else if sonuc.is_none() {
                        self.bildirim = Some(once_calistir_mesaji);
                    }
                }
                KeyCode::Down => {
                    asagi_kaydir = true;
                }
                KeyCode::Up => {
                    self.kaydirma = self.kaydirma.saturating_sub(1);
                }
                _ => {
                    if satir_duzenle(girdi, imlec, t) && basarili {
                        *sonuc = None;
                    }
                }
            }
        }
        if asagi_kaydir {
            self.kaydirma_ekle(1);
        }

        if let Some(komut) = calistirilacak_komut {
            let yeni_sonuc = match derleyici::komut_calistir(&komut) {
                Ok(c) if c.basarili => KomutSonucu::Basarili { cikti: c.cikti },
                Ok(c) => KomutSonucu::Sistem(c.cikti),
                Err(h) => KomutSonucu::Sistem(self.sistem_mesaji(&h)),
            };
            let tamam = matches!(yeni_sonuc, KomutSonucu::Basarili { .. });
            if let AdimDurumu::Komut { sonuc, .. } = &mut self.durum {
                *sonuc = Some(yeni_sonuc);
            }
            if tamam {
                self.kuyruk.simdiki_tamamla();
            }
        }
    }

    fn kod_tusu(&mut self, t: KeyEvent) {
        let alt = t.modifiers.contains(KeyModifiers::ALT);
        let once_calistir_mesaji = self.icerik.ui("tab_once_calistir").to_string();
        let mut asagi_kaydir = false;
        let AdimDurumu::Kod {
            satirlar,
            aktif_satir,
            imlec,
            kod_kaydir_farki,
            sonuc,
            cozum_acik,
        } = &mut self.durum
        else {
            return;
        };
        let duzenlenebilirler: Vec<usize> = satirlar
            .iter()
            .enumerate()
            .filter(|(_, s)| s.duzenlenebilir)
            .map(|(i, _)| i)
            .collect();
        let basarili = matches!(sonuc, Some(KodSonucu::Basarili { .. }));
        let maks_fark = satirlar.len() as i16;

        match t.code {
            KeyCode::Enter if basarili => {
                self.kuyruk.simdiki_tamamla();
                self.ileri();
            }
            KeyCode::Enter => {
                *sonuc = Some(KodSonucu::Derleniyor);
                *cozum_acik = false;
                self.derleme_bekliyor = true;
            }
            KeyCode::Tab | KeyCode::F(2) => {
                if matches!(
                    sonuc,
                    Some(KodSonucu::Hata { .. }) | Some(KodSonucu::CiktiYanlis { .. })
                ) {
                    *cozum_acik = !*cozum_acik;
                    self.kaydirma = 0;
                } else if sonuc.is_none() {
                    self.bildirim = Some(once_calistir_mesaji);
                }
            }
            KeyCode::Up if alt => {
                *kod_kaydir_farki = kod_kaydir_farki
                    .saturating_sub(3)
                    .clamp(-maks_fark, maks_fark);
            }
            KeyCode::Down if alt => {
                *kod_kaydir_farki = kod_kaydir_farki
                    .saturating_add(3)
                    .clamp(-maks_fark, maks_fark);
            }
            KeyCode::Up | KeyCode::Down => {
                if duzenlenebilirler.len() > 1 {
                    *aktif_satir = if t.code == KeyCode::Up {
                        aktif_satir.saturating_sub(1)
                    } else {
                        (*aktif_satir + 1).min(duzenlenebilirler.len() - 1)
                    };
                    let uzunluk = satirlar[duzenlenebilirler[*aktif_satir]].metin.len();
                    *imlec = (*imlec).min(uzunluk);
                    *kod_kaydir_farki = 0;
                } else if t.code == KeyCode::Down {
                    asagi_kaydir = true;
                } else {
                    self.kaydirma = self.kaydirma.saturating_sub(1);
                }
            }
            _ => {
                if let Some(&i) = duzenlenebilirler.get(*aktif_satir) {
                    let onceki_imlec = *imlec;
                    let degisti = satir_duzenle(&mut satirlar[i].metin, imlec, t);
                    if degisti || *imlec != onceki_imlec {
                        *kod_kaydir_farki = 0;
                    }
                    if degisti && basarili {
                        *sonuc = None;
                    }
                }
            }
        }
        if asagi_kaydir {
            self.kaydirma_ekle(1);
        }
    }

    pub fn bekleyen_derlemeyi_yap(&mut self) {
        self.derleme_bekliyor = false;
        let Gorunum::Adim(Adim::Kod {
            beklenen_cikti,
            alternatif_ciktilar,
            tek_hata_modu,
            hata: rehberler,
            cikti_neden,
            cikti_cozum,
            ..
        }) = self.gorunum()
        else {
            return;
        };
        let tek_hata_modu = *tek_hata_modu;
        let AdimDurumu::Kod { satirlar, .. } = &self.durum else {
            return;
        };
        let mut kaynak: String = satirlar
            .iter()
            .map(|s| s.metin.iter().collect::<String>())
            .collect::<Vec<_>>()
            .join("\n");
        kaynak.push('\n');

        let cikti_kisaltma_eki = self.icerik.ui("cikti_kisaltildi");
        let zaman_asimi_eki = self.icerik.ui("zaman_asimi_etiketi");

        let yeni = match derleyici::derle_ve_calistir(&kaynak) {
            Sonuc::Calisti { mut cikti, tasti } => {
                if tasti {
                    cikti.push('\n');
                    cikti.push_str(cikti_kisaltma_eki);
                    KodSonucu::CiktiYanlis {
                        cikti,
                        beklenen: beklenen_cikti.clone().unwrap_or_default(),
                        neden: self.icerik.ui("zaman_asimi_neden").to_string(),
                        cozum: self.icerik.ui("zaman_asimi_cozum").to_string(),
                    }
                } else {
                    match beklenen_cikti {
                        None => KodSonucu::Basarili {
                            cikti,
                            esnek_not: None,
                        },
                        Some(b) => match cikti_degerlendir(&cikti, b, alternatif_ciktilar) {
                            CiktiDurumu::TamEslesme => KodSonucu::Basarili {
                                cikti,
                                esnek_not: None,
                            },
                            CiktiDurumu::EsnekEslesme(eslesen_satir) => {
                                let not = self
                                    .icerik
                                    .ui("esnek_basarili")
                                    .replace("{yazilan}", &eslesen_satir)
                                    .replace("{beklenen}", b);
                                KodSonucu::Basarili {
                                    cikti,
                                    esnek_not: Some(not),
                                }
                            }
                            CiktiDurumu::Uymadi => {
                                let bos = cikti.trim().is_empty();
                                let (neden, cozum) = if bos {
                                    (
                                        self.icerik.ui("cikti_bos_neden").to_string(),
                                        cikti_cozum.clone().unwrap_or_else(|| {
                                            self.icerik.ui("cikti_bos_cozum").into()
                                        }),
                                    )
                                } else {
                                    (
                                        cikti_neden.clone().unwrap_or_else(|| {
                                            self.icerik.ui("cikti_neden_varsayilan").into()
                                        }),
                                        cikti_cozum.clone().unwrap_or_else(|| {
                                            self.icerik.ui("cikti_cozum_varsayilan").into()
                                        }),
                                    )
                                };
                                KodSonucu::CiktiYanlis {
                                    cikti,
                                    beklenen: b.clone(),
                                    neden,
                                    cozum,
                                }
                            }
                        },
                    }
                }
            }
            Sonuc::CalismaHatasi {
                mut cikti,
                zaman_asimi,
                tasti,
            } => {
                if tasti {
                    cikti.push('\n');
                    cikti.push_str(cikti_kisaltma_eki);
                }
                if zaman_asimi {
                    if !cikti.is_empty() && !cikti.ends_with('\n') {
                        cikti.push('\n');
                    }
                    cikti.push_str(zaman_asimi_eki);
                }
                // Zaman aşımı veya çalışma zamanı paniği her zaman kendi açık nedenini gösterir;
                // dersin yanlış-çıktı mesajı tarafından asla gölgelenmez!
                let (neden_k, cozum_k) = if zaman_asimi {
                    ("zaman_asimi_neden", "zaman_asimi_cozum")
                } else {
                    ("calisma_hatasi_neden", "calisma_hatasi_cozum")
                };
                KodSonucu::CiktiYanlis {
                    cikti,
                    beklenen: beklenen_cikti.clone().unwrap_or_default(),
                    neden: self.icerik.ui(neden_k).to_string(),
                    cozum: self.icerik.ui(cozum_k).to_string(),
                }
            }
            Sonuc::Derlenmedi { tanilar } => {
                let gosterilecek_dilim = if tek_hata_modu {
                    &tanilar[..1]
                } else {
                    &tanilar[..]
                };
                let ham = gosterilecek_dilim
                    .iter()
                    .map(|t| t.metin.as_str())
                    .collect::<Vec<_>>()
                    .join("\n\n");
                let (mut neden, cozum) = match hata::rehber_bul(
                    gosterilecek_dilim,
                    rehberler,
                    &self.icerik.genel_hatalar,
                ) {
                    Some(r) => (r.neden.clone(), r.cozum.clone()),
                    None => (
                        self.icerik.ui("genel_neden_yok").to_string(),
                        self.icerik.ui("genel_cozum_yok").to_string(),
                    ),
                };
                if tek_hata_modu && tanilar.len() > 1 {
                    let ust_not = self
                        .icerik
                        .ui("tek_hata_ilerleme")
                        .replace("{kalan}", &tanilar.len().to_string());
                    neden = format!("{ust_not}\n\n{}", neden.trim_start());
                } else if !tek_hata_modu && tanilar.len() > 1 {
                    let ek = self
                        .icerik
                        .ui("coklu_hata_notu")
                        .replace("{sayi}", &tanilar.len().to_string());
                    neden = format!("{}\n\n{ek}", neden.trim_end());
                }
                KodSonucu::Hata { ham, neden, cozum }
            }
            Sonuc::Sistem(h) => KodSonucu::Sistem(self.sistem_mesaji(&h)),
        };
        let basarili = matches!(yeni, KodSonucu::Basarili { .. });
        if let AdimDurumu::Kod { sonuc, .. } = &mut self.durum {
            *sonuc = Some(yeni);
        }
        if basarili {
            self.kuyruk.simdiki_tamamla();
        }
        self.kaydirma = 0;
    }

    // -----------------------------------------------------------------------
    // Arama
    // -----------------------------------------------------------------------

    fn arama_ac(&mut self) {
        self.arama = Some(AramaDurumu {
            metin: Vec::new(),
            imlec: 0,
            sonuclar: Vec::new(),
            secili: 0,
        });
    }

    fn arama_tusu(&mut self, t: KeyEvent) {
        let ctrl_yalniz =
            t.modifiers.contains(KeyModifiers::CONTROL) && !t.modifiers.contains(KeyModifiers::ALT);
        if ctrl_yalniz && matches!(t.code, KeyCode::Char('f') | KeyCode::Char('F')) {
            self.arama = None;
            return;
        }
        let Some(a) = &mut self.arama else { return };
        match t.code {
            KeyCode::Esc => self.arama = None,
            KeyCode::Up => a.secili = a.secili.saturating_sub(1),
            KeyCode::Down => {
                if !a.sonuclar.is_empty() {
                    a.secili = (a.secili + 1).min(a.sonuclar.len() - 1);
                }
            }
            KeyCode::Enter => {
                if let Some(&terim) = a.sonuclar.get(a.secili) {
                    let ad = self.icerik.sozluk[terim].ad.clone();
                    let anahtar = match self.kuyruk.tekrar_ekle(terim) {
                        EklemeSonucu::Eklendi => "arama_eklendi",
                        EklemeSonucu::ZatenVar => "arama_zaten_var",
                    };
                    self.bildirim = Some(self.icerik.ui(anahtar).replace("{terim}", &ad));
                    self.arama = None;
                }
            }
            _ => {
                if satir_duzenle(&mut a.metin, &mut a.imlec, t) {
                    a.sonuclar =
                        arama::ara(&self.icerik.sozluk, &a.metin.iter().collect::<String>());
                    a.secili = 0;
                }
            }
        }
    }
}

/// Terminal komut satırında alışkanlıkla yazılan `PS>`, `$` veya `>` öneklerini temizler.
fn istem_onekini_temizle(yazilan: &str) -> String {
    let mut s = yazilan.split_whitespace().collect::<Vec<_>>().join(" ");
    for onek in ["PS> ", "ps> ", "PS>", "ps>", "$ ", "> "] {
        if let Some(kalan) = s.strip_prefix(onek) {
            s = kalan.trim_start().to_string();
            break;
        }
    }
    s.replace("rustc.exe ", "rustc ")
        .replace("cargo.exe ", "cargo ")
        .replace("--explain=", "--explain ")
}

/// Program adı (`rustc`, `cargo`) Windows uyumu için büyük/küçük harf duyarsız,
/// ancak bayraklar (`-V`, `--version`, `E0384`) gerçek hayattaki gibi büyük/küçük harf duyarlıdır.
fn komut_eslesir_mi(kabul: &str, yazilan: &str) -> bool {
    let mut kp = kabul.split_whitespace();
    let mut yp = yazilan.split_whitespace();
    let (Some(k_ad), Some(y_ad)) = (kp.next(), yp.next()) else {
        return false;
    };
    if !k_ad.eq_ignore_ascii_case(y_ad) {
        return false;
    }
    kp.eq(yp)
}

/// Akıllı tek satır düzenleyici: Smart Home, Ctrl+←/→ kelime atlama, Ctrl+U satır sıfırlama,
/// Ctrl/Alt+Backspace kelime silme ve Windows Türkçe klavye `AltGr` (`CONTROL | ALT`) destekler.
fn satir_duzenle(metin: &mut Vec<char>, imlec: &mut usize, t: KeyEvent) -> bool {
    *imlec = (*imlec).min(metin.len());
    let ctrl = t.modifiers.contains(KeyModifiers::CONTROL);
    let alt = t.modifiers.contains(KeyModifiers::ALT);
    let ctrl_yalniz = ctrl && !alt;

    if ctrl_yalniz && matches!(t.code, KeyCode::Char('u') | KeyCode::Char('U')) {
        let girinti = metin.iter().take_while(|c| **c == ' ').count();
        metin.truncate(girinti);
        *imlec = girinti;
        return true;
    }

    match t.code {
        // `!ctrl || alt`: Windows'ta `AltGr` (`CONTROL | ALT`) ile yazılan `{ } [ ] | \` kabul edilir!
        KeyCode::Char(c) if !c.is_control() && (!ctrl || alt) => {
            metin.insert(*imlec, c);
            *imlec += 1;
            true
        }
        KeyCode::Backspace if (ctrl || alt) && *imlec > 0 => {
            let hedef = onceki_kelime_konumu(metin, *imlec);
            metin.drain(hedef..*imlec);
            *imlec = hedef;
            true
        }
        KeyCode::Backspace if *imlec > 0 => {
            *imlec -= 1;
            metin.remove(*imlec);
            true
        }
        KeyCode::Delete if *imlec < metin.len() => {
            metin.remove(*imlec);
            true
        }
        KeyCode::Left if ctrl_yalniz => {
            *imlec = onceki_kelime_konumu(metin, *imlec);
            false
        }
        KeyCode::Right if ctrl_yalniz => {
            *imlec = sonraki_kelime_konumu(metin, *imlec);
            false
        }
        KeyCode::Left => {
            *imlec = imlec.saturating_sub(1);
            false
        }
        KeyCode::Right => {
            *imlec = (*imlec + 1).min(metin.len());
            false
        }
        KeyCode::Home => {
            // Smart Home: önce girinti sonuna, zaten oradaysa 0. sütuna git
            let girinti = metin.iter().take_while(|c| **c == ' ').count();
            *imlec = if *imlec == girinti { 0 } else { girinti };
            false
        }
        KeyCode::End => {
            *imlec = metin.len();
            false
        }
        _ => false,
    }
}

fn onceki_kelime_konumu(metin: &[char], mut i: usize) -> usize {
    while i > 0 && !metin[i - 1].is_alphanumeric() {
        i -= 1;
    }
    while i > 0 && metin[i - 1].is_alphanumeric() {
        i -= 1;
    }
    i
}

fn sonraki_kelime_konumu(metin: &[char], mut i: usize) -> usize {
    let n = metin.len();
    while i < n && !metin[i].is_alphanumeric() {
        i += 1;
    }
    while i < n && metin[i].is_alphanumeric() {
        i += 1;
    }
    i
}

// ---------------------------------------------------------------------------
// Esnek Çıktı Karşılaştırıcı ("Farklı yazmışsın ama olur!")
// ---------------------------------------------------------------------------

enum CiktiDurumu {
    TamEslesme,
    EsnekEslesme(String),
    Uymadi,
}

fn ondalik_normallestir(mut token: String) -> String {
    if token.contains('.') {
        while token.ends_with('0') {
            token.pop();
        }
        if token.ends_with('.') {
            token.push('0');
        }
    }
    token
}

fn sayilari_ayikla(s: &str) -> Vec<String> {
    let mut v = Vec::new();
    let karakterler: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < karakterler.len() {
        let negatif = karakterler[i] == '-'
            && i + 1 < karakterler.len()
            && karakterler[i + 1].is_ascii_digit()
            && (i == 0 || !karakterler[i - 1].is_alphanumeric());
        if negatif || karakterler[i].is_ascii_digit() {
            let mut token = String::new();
            if negatif {
                token.push('-');
                i += 1;
            }
            while i < karakterler.len() && karakterler[i].is_ascii_digit() {
                token.push(karakterler[i]);
                i += 1;
            }
            if i + 1 < karakterler.len()
                && karakterler[i] == '.'
                && karakterler[i + 1].is_ascii_digit()
            {
                token.push('.');
                i += 1;
                while i < karakterler.len() && karakterler[i].is_ascii_digit() {
                    token.push(karakterler[i]);
                    i += 1;
                }
            }
            v.push(ondalik_normallestir(token));
        } else {
            i += 1;
        }
    }
    v
}

/// Kelimeleri normalize eder; rakamlar arasındaki ondalık noktayı (`12.50` -> `12.5`) bozmaz.
fn kelimelere_normallestir(s: &str) -> Vec<String> {
    let sade = arama::sadelestir(s);
    let kar: Vec<char> = sade.chars().collect();
    let mut parcalanmis = String::with_capacity(sade.len());
    for i in 0..kar.len() {
        let c = kar[i];
        let ondalik_nokta = c == '.'
            && i > 0
            && i + 1 < kar.len()
            && kar[i - 1].is_ascii_digit()
            && kar[i + 1].is_ascii_digit();
        if c.is_alphanumeric() || ondalik_nokta {
            parcalanmis.push(c);
        } else {
            parcalanmis.push(' ');
        }
    }
    parcalanmis
        .split_whitespace()
        .map(|w| {
            if w.chars().all(|c| c.is_ascii_digit() || c == '.') && w.contains('.') {
                ondalik_normallestir(w.to_string())
            } else {
                w.to_string()
            }
        })
        .collect()
}

/// Alt dize eşleşmesinde sayısal/işaret/ondalık sınırlarını korur:
/// `"Toplam: 105"` içinde `"Toplam: 10"` veya `"-300 TL"` içinde `"300 TL"` eşleşmez!
fn sinirli_icerir_mi(satir: &str, aranan: &str) -> bool {
    if aranan.is_empty() {
        return false;
    }
    let ilk_kar = aranan.chars().next().unwrap();
    let son_kar = aranan.chars().last().unwrap();
    for (bas, _) in satir.match_indices(aranan) {
        let bitis = bas + aranan.len();
        let onceki = satir[..bas].chars().next_back();
        let sonraki = satir[bitis..].chars().next();

        let sol_ok = if ilk_kar.is_ascii_digit() {
            !matches!(onceki, Some(c) if c.is_ascii_digit() || c == '-' || c == '.')
        } else if ilk_kar.is_alphanumeric() {
            !matches!(onceki, Some(c) if c.is_alphanumeric())
        } else {
            true
        };

        let sag_ok = if son_kar.is_ascii_digit() {
            let ondalik_devam = sonraki == Some('.')
                && satir[bitis..]
                    .chars()
                    .nth(1)
                    .is_some_and(|c| c.is_ascii_digit());
            !matches!(sonraki, Some(c) if c.is_ascii_digit()) && !ondalik_devam
        } else if son_kar.is_alphanumeric() {
            !matches!(sonraki, Some(c) if c.is_alphanumeric())
        } else {
            true
        };

        if sol_ok && sag_ok {
            return true;
        }
    }
    false
}

fn satir_hedefle_esnek_uyusur_mu(satir: &str, hedef: &str) -> bool {
    let hedef_kelimeler = kelimelere_normallestir(hedef);
    if hedef_kelimeler.is_empty() {
        return false;
    }
    let satir_kelimeler = kelimelere_normallestir(satir);
    if !satir_kelimeler
        .windows(hedef_kelimeler.len())
        .any(|pencere| pencere == hedef_kelimeler.as_slice())
    {
        return false;
    }
    let hedef_sayilar = sayilari_ayikla(hedef);
    if !hedef_sayilar.is_empty() {
        let satir_sayilar = sayilari_ayikla(satir);
        if !satir_sayilar
            .windows(hedef_sayilar.len())
            .any(|pencere| pencere == hedef_sayilar.as_slice())
        {
            return false;
        }
    }
    true
}

/// Çok satırlı bir hedefin tüm boş olmayan satırlarını, çıktının satırları içinde aynı sırada arar.
fn coklu_satir_eslesir_mi<F>(cikti: &str, hedef: &str, eslestir: F) -> Option<String>
where
    F: Fn(&str, &str) -> bool,
{
    let hedef_satirlar: Vec<&str> = hedef.lines().filter(|l| !l.trim().is_empty()).collect();
    if hedef_satirlar.is_empty() {
        return None;
    }
    let cikti_satirlar: Vec<&str> = cikti.lines().collect();
    let mut arama_basi = 0usize;
    let mut eslesenler = Vec::new();
    for h in &hedef_satirlar {
        let mut bulundu = None;
        for (i, satir) in cikti_satirlar.iter().enumerate().skip(arama_basi) {
            if eslestir(satir, h) {
                bulundu = Some(i);
                eslesenler.push(satir.trim());
                break;
            }
        }
        let idx = bulundu?;
        arama_basi = idx + 1;
    }
    Some(eslesenler.join(" | "))
}

fn cikti_degerlendir(cikti: &str, beklenen: &str, alternatifler: &[String]) -> CiktiDurumu {
    // 1) Panik / çökme çıktısı varsa (ör. assert_eq! patladıysa) önce kontrol et ve ASLA kabul etme!
    if cikti.contains("panicked at") || cikti.contains("assertion") {
        return CiktiDurumu::Uymadi;
    }

    // 2) Birebir sınır-kontrollü beklenen çıktı var mı? (Tek veya çok satırlı)
    if coklu_satir_eslesir_mi(cikti, beklenen, sinirli_icerir_mi).is_some() {
        return CiktiDurumu::TamEslesme;
    }

    // 3) Büyük/küçük harf, noktalama veya Türkçe/şapkalı karakter farkıyla uyuyor mu?
    if let Some(eslesen) = coklu_satir_eslesir_mi(cikti, beklenen, satir_hedefle_esnek_uyusur_mu) {
        return CiktiDurumu::EsnekEslesme(eslesen);
    }

    // 4) Dersin tanımladığı alternatif çıktılardan biriyle uyuşuyor mu?
    for alt in alternatifler {
        if let Some(eslesen) = coklu_satir_eslesir_mi(cikti, alt, sinirli_icerir_mi) {
            return CiktiDurumu::EsnekEslesme(eslesen);
        }
        if let Some(eslesen) = coklu_satir_eslesir_mi(cikti, alt, satir_hedefle_esnek_uyusur_mu) {
            return CiktiDurumu::EsnekEslesme(eslesen);
        }
    }

    CiktiDurumu::Uymadi
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn sayi_ve_isaret_sinirlari_yanlis_pozitifi_engeller() {
        assert!(matches!(
            cikti_degerlendir("Toplam: 105\n", "Toplam: 10", &[]),
            CiktiDurumu::Uymadi
        ));
        assert!(matches!(
            cikti_degerlendir("Enerji: 900\n", "Enerji: 90", &[]),
            CiktiDurumu::Uymadi
        ));
        assert!(matches!(
            cikti_degerlendir("Sonuç: -300 TL\n", "300 TL", &["300 TL".into()]),
            CiktiDurumu::Uymadi
        ));
        assert!(matches!(
            cikti_degerlendir("Şimşek yeni hızı: 12.55\n", "Şimşek yeni hızı: 12.5", &[]),
            CiktiDurumu::Uymadi
        ));
        // Ondalık sıfır normalizasyonu (12.50 == 12.5) esnek kabul edilmeli
        assert!(matches!(
            cikti_degerlendir("Şimşek yeni hızı: 12.50\n", "Şimşek yeni hızı: 12.5", &[]),
            CiktiDurumu::EsnekEslesme(_)
        ));
        // Şapkalı harf (hâlâ vs hala) esnek kabul edilmeli
        assert!(matches!(
            cikti_degerlendir("Kitap hala benim: Rust\n", "Kitap hâlâ benim: Rust", &[]),
            CiktiDurumu::EsnekEslesme(_)
        ));
    }

    #[test]
    fn windows_turkce_altgr_sembolleri_satir_duzenlede_kabul_edilir() {
        let mut metin = Vec::new();
        let mut imlec = 0;
        for ch in ['{', '}', '[', ']', '|', '\\'] {
            let ev = KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL | KeyModifiers::ALT);
            assert!(
                satir_duzenle(&mut metin, &mut imlec, ev),
                "AltGr ile '{ch}' yazılamadı!"
            );
        }
        assert_eq!(metin.iter().collect::<String>(), "{}[]|\\");
    }

    #[test]
    fn komut_bayraklari_buyuk_kucuk_harf_duyarli_program_adi_duyarsiz() {
        assert!(komut_eslesir_mi("rustc -V", "RUSTC -V"));
        assert!(!komut_eslesir_mi("rustc -V", "rustc -v"));
        assert!(!komut_eslesir_mi(
            "rustc --explain E0384",
            "rustc --explain e0384"
        ));
    }
}
