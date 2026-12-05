//! İki aşamalı hata rehberi.
//! Derleyicinin İngilizce hatasını alır ve şu sırayla açıklamayı bulur:
//!   1. İlk tanının (`tanilar[0]`) ders içi özel rehberi
//!   2. Eğer ilk tanı bir sözdizimi/ayrıştırma hatasıysa (`kod.is_none()`), genel hata rehberi
//!      (böylece en üstteki sözdizimi hatası, ikincil tetiklenen başka bir hatayla maskelenmez)
//!   3. Diğer tanılarda dersin özel rehberi
//!   4. İlk tanının genel hata rehberi (`hatalar.toml`)
//!   5. Hiçbiri yoksa, mesajı nasıl okuyacağını anlatan genel bir yönlendirme

use crate::derleyici::Tani;
use crate::icerik::HataRehberi;

fn eslesir(r: &HataRehberi, t: &Tani) -> bool {
    if r.kod.is_none() && r.desen.is_none() {
        return false;
    }
    if let Some(beklenen_kod) = &r.kod
        && t.kod.as_deref() != Some(beklenen_kod.as_str())
    {
        return false;
    }
    if let Some(d) = &r.desen
        && !t.mesaj.contains(d.as_str())
        && !t.metin.contains(d.as_str())
    {
        return false;
    }
    true
}

/// Birden fazla derleyici hatası varsa en üstteki temel hatayı önceliklendirerek uygun rehberi bulur.
pub fn rehber_bul<'a>(
    tanilar: &[Tani],
    ders_rehberleri: &'a [HataRehberi],
    genel: &'a [HataRehberi],
) -> Option<&'a HataRehberi> {
    let ilk = tanilar.first()?;
    // 1) İlk tanı için dersin kendi özel rehberi
    if let Some(r) = ders_rehberleri.iter().find(|r| eslesir(r, ilk)) {
        return Some(r);
    }
    // 2) İlk tanı sözdizimi/ayrıştırma hatasıysa (kod yok) önce genel rehberden eşleştir
    if ilk.kod.is_none()
        && let Some(r) = genel.iter().find(|r| eslesir(r, ilk))
    {
        return Some(r);
    }
    // 3) Kalan tanılarda dersin özel rehberi
    for t in &tanilar[1..] {
        if let Some(r) = ders_rehberleri.iter().find(|r| eslesir(r, t)) {
            return Some(r);
        }
    }
    // 4) İlk tanı için genel rehber
    genel.iter().find(|r| eslesir(r, ilk))
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn ayni_hata_kodunda_farkli_desenleri_ayirt_eder() {
        let rehberler = vec![
            HataRehberi {
                kod: Some("E0308".into()),
                desen: Some("found `()`".into()),
                neden: "Noktalı virgül yüzünden boş döndü".into(),
                cozum: "Noktalı virgülü sil".into(),
            },
            HataRehberi {
                kod: Some("E0308".into()),
                desen: Some("found `&str`".into()),
                neden: "Sayı yerine metin verildi".into(),
                cozum: "Tırnakları kaldır".into(),
            },
        ];
        let tani = Tani {
            kod: Some("E0308".into()),
            mesaj: "mismatched types".into(),
            metin: "error[E0308]: mismatched types\n expected `u32`, found `&str`".into(),
        };
        let bulunan = rehber_bul(&[tani], &rehberler, &[]).unwrap();
        assert_eq!(bulunan.neden, "Sayı yerine metin verildi");
    }
}
