//! Dinamik ders kuyruğu.
//!
//! Tamamlanan adımlar hem sıra numarasıyla hem de dersin kararlı kimliğiyle (`ders_kimlik`)
//! saklanır; böylece araya yeni bir ders eklense bile kullanıcının tamamladığı dersler
//! ve sırada bekleyen `Kısa Tekrar` düğümleri kaybolmaz veya yanlış derse kaymaz.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tur {
    /// Bir dersin normal adımı
    Adim { ders: usize, adim: usize },
    /// Aramayla araya eklenen kısa tekrar (sözlükteki terimin sırası)
    Tekrar { terim: usize, ders: usize },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dugum {
    pub tur: Tur,
    pub tamam: bool,
    #[serde(default)]
    pub ders_kimlik: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Kuyruk {
    pub ogeler: Vec<Dugum>,
    pub konum: usize,
}

pub enum EklemeSonucu {
    Eklendi,
    ZatenVar,
}

impl Kuyruk {
    /// `(ders_kimligi, adim_sayisi)` diliminden taze kuyruk kurar.
    pub fn yeni_kimlikli(dersler: &[(String, usize)]) -> Self {
        let mut ogeler = Vec::new();
        for (ders, (kimlik, n)) in dersler.iter().enumerate() {
            for adim in 0..*n {
                ogeler.push(Dugum {
                    tur: Tur::Adim { ders, adim },
                    tamam: false,
                    ders_kimlik: kimlik.clone(),
                });
            }
        }
        Kuyruk { ogeler, konum: 0 }
    }

    #[cfg(test)]
    pub fn yeni(adim_sayilari: &[usize]) -> Self {
        let v: Vec<(String, usize)> = adim_sayilari
            .iter()
            .enumerate()
            .map(|(i, &n)| (format!("ders_{i}"), n))
            .collect();
        Self::yeni_kimlikli(&v)
    }

    /// Kayıtlı kuyruğu ders kimliklerine (`ders_kimlik`) göre yeni müfredata güvenle eşler;
    /// araya yeni ders eklense dahi tamamlanan adımları ve bekleyen Kısa Tekrarları korur.
    pub fn geri_yukle(kayitli: Kuyruk, dersler: &[(String, usize)], sozluk_boyutu: usize) -> Self {
        let mut taze = Self::yeni_kimlikli(dersler);

        // 1) Kararlı ders kimliğine göre tamamlanan adımları aktar (eski kayıtlarda kimlik boşsa indekse düşer)
        for d in &mut taze.ogeler {
            if let Tur::Adim { ders, adim } = d.tur {
                let kimlik = &d.ders_kimlik;
                let tamamlandi = kayitli.ogeler.iter().any(|k| {
                    if !k.tamam {
                        return false;
                    }
                    if let Tur::Adim { ders: kd, adim: ka } = k.tur {
                        if !k.ders_kimlik.is_empty() {
                            k.ders_kimlik == *kimlik && ka == adim
                        } else {
                            kd == ders && ka == adim
                        }
                    } else {
                        false
                    }
                });
                if tamamlandi {
                    d.tamam = true;
                }
            }
        }

        // 2) Müfredat birebir aynıysa (tüm normal adımlar aynı sırada ve eksiksizse) kayıtlı kuyruğu koru
        let kayitli_adimlar: Vec<Tur> = kayitli
            .ogeler
            .iter()
            .filter(|d| matches!(d.tur, Tur::Adim { .. }))
            .map(|d| d.tur)
            .collect();
        let taze_adimlar: Vec<Tur> = taze.ogeler.iter().map(|d| d.tur).collect();
        let mufredat_ayni = !kayitli.ogeler.is_empty()
            && kayitli.konum < kayitli.ogeler.len()
            && kayitli_adimlar == taze_adimlar
            && kayitli.ogeler.iter().all(|d| match d.tur {
                Tur::Adim { ders, .. } => {
                    ders < dersler.len()
                        && (d.ders_kimlik.is_empty() || d.ders_kimlik == dersler[ders].0)
                }
                Tur::Tekrar { terim, ders } => terim < sozluk_boyutu && ders < dersler.len(),
            });

        if mufredat_ayni {
            let mut korunan = kayitli;
            for d in &mut korunan.ogeler {
                let di = match d.tur {
                    Tur::Adim { ders, .. } | Tur::Tekrar { ders, .. } => ders,
                };
                if d.ders_kimlik.is_empty() && di < dersler.len() {
                    d.ders_kimlik = dersler[di].0.clone();
                }
            }
            return korunan;
        }

        // 3) Müfredat değiştiyse ilk tamamlanmamış adıma konumlan; hepsi tamamsa son adımda kal
        if let Some(ilk_eksik) = taze.ogeler.iter().position(|d| !d.tamam) {
            taze.konum = ilk_eksik;
        } else {
            taze.konum = taze.ogeler.len().saturating_sub(1);
        }
        for k in &kayitli.ogeler {
            if let Tur::Tekrar { terim, .. } = k.tur
                && !k.tamam
                && terim < sozluk_boyutu
            {
                let _ = taze.tekrar_ekle(terim);
            }
        }
        taze
    }

    pub fn simdiki(&self) -> &Dugum {
        &self.ogeler[self.konum]
    }

    pub fn simdiki_tamamla(&mut self) {
        self.ogeler[self.konum].tamam = true;
    }

    pub fn simdiki_ders(&self) -> usize {
        match self.simdiki().tur {
            Tur::Adim { ders, .. } | Tur::Tekrar { ders, .. } => ders,
        }
    }

    pub fn tamamlanan_sayisi(&self) -> usize {
        self.ogeler.iter().filter(|d| d.tamam).count()
    }

    pub fn ileri(&mut self) -> bool {
        if self.konum + 1 < self.ogeler.len() {
            self.konum += 1;
            true
        } else {
            false
        }
    }

    pub fn geri(&mut self) -> bool {
        if self.konum > 0 {
            self.konum -= 1;
            true
        } else {
            false
        }
    }

    /// Belirli bir dersin ilk adımına konumlanır (önceki tamamlanma durumlarını bozmaz).
    pub fn derse_git(&mut self, hedef: usize) {
        if let Some(i) = self
            .ogeler
            .iter()
            .position(|d| matches!(d.tur, Tur::Adim { ders, .. } if ders >= hedef))
        {
            self.konum = i;
        }
    }

    pub fn tekrar_ekle(&mut self, terim: usize) -> EklemeSonucu {
        // Şu an zaten aynı terimin okunmamış Kısa Tekrar ekranındaysak kopya ekleme
        if let Tur::Tekrar { terim: t, .. } = self.simdiki().tur
            && t == terim
            && !self.simdiki().tamam
        {
            return EklemeSonucu::ZatenVar;
        }

        let ders = self.simdiki_ders();
        let ders_kimlik = self.simdiki().ders_kimlik.clone();
        let mut i = self.konum + 1;
        while i < self.ogeler.len() {
            match self.ogeler[i].tur {
                // Yalnızca henüz okunmamış Kısa Tekrarların arkasına sırala;
                // önceden tamamlanmış Kısa Tekrarların ÖNÜNE ekle ki yeni arama hemen görünsün!
                Tur::Tekrar { terim: t, .. } if !self.ogeler[i].tamam => {
                    if t == terim {
                        return EklemeSonucu::ZatenVar;
                    }
                    i += 1;
                }
                _ => break,
            }
        }
        self.ogeler.insert(
            i,
            Dugum {
                tur: Tur::Tekrar { terim, ders },
                tamam: false,
                ders_kimlik,
            },
        );
        EklemeSonucu::Eklendi
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn tekrar_simdiki_ile_sonraki_arasina_eklenir() {
        let mut k = Kuyruk::yeni(&[3]);
        k.ileri();
        k.tekrar_ekle(7);
        assert_eq!(k.ogeler[2].tur, Tur::Tekrar { terim: 7, ders: 0 });
        assert_eq!(k.ogeler[3].tur, Tur::Adim { ders: 0, adim: 2 });
    }

    #[test]
    fn birden_fazla_tekrar_arama_sirasini_korur() {
        let mut k = Kuyruk::yeni(&[2]);
        k.tekrar_ekle(1);
        k.tekrar_ekle(2);
        assert_eq!(k.ogeler[1].tur, Tur::Tekrar { terim: 1, ders: 0 });
        assert_eq!(k.ogeler[2].tur, Tur::Tekrar { terim: 2, ders: 0 });
    }

    #[test]
    fn ayni_tekrar_iki_kez_eklenmez() {
        let mut k = Kuyruk::yeni(&[2]);
        k.tekrar_ekle(1);
        assert!(matches!(k.tekrar_ekle(1), EklemeSonucu::ZatenVar));
        assert_eq!(k.ogeler.len(), 3);
        // Tekrarın üstüne geçince de aynı terim tekrar eklenmemeli
        k.ileri();
        assert!(matches!(k.tekrar_ekle(1), EklemeSonucu::ZatenVar));
    }

    #[test]
    fn araya_yeni_ders_eklenince_kararli_kimlikle_ilerleme_kaymaz() {
        let eski_mufredat = vec![("degiskenler".to_string(), 2), ("sahiplik".to_string(), 2)];
        let mut eski = Kuyruk::yeni_kimlikli(&eski_mufredat);
        eski.ogeler[0].tamam = true;
        eski.ogeler[1].tamam = true;
        eski.ogeler[2].tamam = true; // "sahiplik" adım 0 tamamlandı!
        eski.konum = 2;
        eski.tekrar_ekle(3); // bekleyen tekrar

        // Araya "ara_ders" eklendi!
        let yeni_mufredat = vec![
            ("degiskenler".to_string(), 2),
            ("ara_ders".to_string(), 2),
            ("sahiplik".to_string(), 2),
        ];
        let yuklenen = Kuyruk::geri_yukle(eski, &yeni_mufredat, 10);
        // "ara_ders" tamamlanmamış kalmalı, "sahiplik" adım 0 ise hâlâ tamamlanmış olmalı!
        assert!(!yuklenen.ogeler[2].tamam);
        let sahiplik_ilk = yuklenen
            .ogeler
            .iter()
            .find(|d| d.ders_kimlik == "sahiplik")
            .unwrap();
        assert!(sahiplik_ilk.tamam);
        assert!(
            yuklenen
                .ogeler
                .iter()
                .any(|d| matches!(d.tur, Tur::Tekrar { terim: 3, .. }))
        );
    }
}
