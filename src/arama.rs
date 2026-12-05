//! Sağ üstteki arama çubuğunun motoru.
//! Kullanıcı eksik ya da hatalı yazsa bile (örn. "degisken", "printn") ilgili
//! kavramı bulmaya çalışır. Dışarıdan kütüphane kullanmaz.

use crate::icerik::Terim;

/// Türkçe karakterleri ve şapkalı harfleri sadeleştirip küçük harfe çevirir:
/// "Değişken" -> "degisken", "hâlâ" -> "hala", "İNDEKS" -> "indeks"
pub fn sadelestir(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c {
            'İ' | 'I' | 'ı' | 'Î' | 'î' => vec!['i'],
            'Â' | 'â' => vec!['a'],
            'Û' | 'û' => vec!['u'],
            'Ş' | 'ş' => vec!['s'],
            'Ç' | 'ç' => vec!['c'],
            'Ğ' | 'ğ' => vec!['g'],
            'Ü' | 'ü' => vec!['u'],
            'Ö' | 'ö' => vec!['o'],
            '\u{0307}' => vec![], // NFD birleştirici nokta
            c => c.to_lowercase().collect(),
        })
        .collect::<String>()
        .trim()
        .to_string()
}

/// İki metin arasındaki düzenleme mesafesi (kaç harf değişirse aynı olurlar).
fn mesafe(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut onceki: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut simdiki = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let maliyet = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            simdiki[j] = (onceki[j] + 1)
                .min(simdiki[j - 1] + 1)
                .min(onceki[j - 1] + maliyet);
        }
        onceki = simdiki;
    }
    onceki[b.len()]
}

fn puanla(sorgu: &str, aday: &str) -> u32 {
    let aday = sadelestir(aday);
    if aday.is_empty() {
        return 0;
    }
    if aday == sorgu {
        return 100;
    }
    let sorgu_uz = sorgu.chars().count();
    let sorgu_alfasayisal = sorgu.chars().all(|c| c.is_alphanumeric());

    if aday.starts_with(sorgu) {
        return 80;
    }

    // 1-2 karakterlik alfasayısal sorgularda ("if", "in", "as", "ok") rastgele kelime içi
    // eşleşmeleri ("main" içinde "in", "lifetime" içinde "if") engelle; kelime başı/tam kelime ara.
    if sorgu_uz <= 2 && sorgu_alfasayisal {
        let kelimeler = aday.split(|c: char| !c.is_alphanumeric());
        if kelimeler.clone().any(|k| k == sorgu) {
            return 85;
        }
        if kelimeler.clone().any(|k| k.starts_with(sorgu)) {
            return 60;
        }
        return 0;
    }

    if aday.contains(sorgu) {
        return 65;
    }

    // Ters içerme: yalnızca anlamlı uzunlukta (>= 4 karakter) ve sorgunun ayrı kelimesi olarak geçen
    // adaylarda geçerli olsun ("format!" içinde "for", "sinif" içinde "if" eşleşmesin!).
    if sorgu_uz >= 4
        && aday.chars().count() >= 4
        && sorgu
            .split(|c: char| !c.is_alphanumeric())
            .any(|k| k == aday)
    {
        return 55;
    }

    // Yazım hatalarına tolerans: bağlaç ("ve") gibi < 3 harfli kelimelerle bulanık eşleşme yapma
    let tolerans = if sorgu_uz >= 6 { 2 } else { 1 };
    if sorgu_uz >= 3 {
        for kelime in aday.split(|c: char| !c.is_alphanumeric()) {
            if kelime.chars().count() >= 3 && mesafe(sorgu, kelime) <= tolerans {
                return 45;
            }
        }
    }
    0
}

/// Sorguya en çok uyan terimlerin sıra numaralarını, en iyiden başlayarak döndürür.
pub fn ara(sozluk: &[Terim], sorgu: &str) -> Vec<usize> {
    let sorgu = sadelestir(sorgu);
    if sorgu.is_empty() {
        return Vec::new();
    }
    let mut sonuclar: Vec<(u32, usize)> = sozluk
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            let mut en_iyi = puanla(&sorgu, &t.ad);
            for d in &t.diger {
                en_iyi = en_iyi.max(puanla(&sorgu, d));
            }
            // Ders başlığı eşleşmesi (ör. "veri tipleri" araması)
            if en_iyi == 0
                && sorgu.chars().count() >= 3
                && let Some(ders) = &t.ders
                && sadelestir(ders).contains(&sorgu)
            {
                en_iyi = 25;
            }
            // Son çare: açıklama metninin içinde geçiyor mu?
            if en_iyi == 0 && sorgu.chars().count() >= 3 && sadelestir(&t.ozet).contains(&sorgu) {
                en_iyi = 20;
            }
            (en_iyi > 0).then_some((en_iyi, i))
        })
        .collect();
    sonuclar.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    sonuclar.into_iter().take(8).map(|(_, i)| i).collect()
}

#[cfg(test)]
mod testler {
    use super::*;

    fn terim(ad: &str, diger: &[&str]) -> Terim {
        Terim {
            ad: ad.into(),
            diger: diger.iter().map(|s| s.to_string()).collect(),
            ozet: String::new(),
            ders: None,
        }
    }

    #[test]
    fn turkce_karakter_olmadan_bulur() {
        let s = vec![terim("let (değişken)", &["değişken"])];
        assert_eq!(ara(&s, "degisken"), vec![0]);
    }

    #[test]
    fn yazim_hatasini_tolere_eder() {
        let s = vec![terim("println!", &["println"])];
        assert_eq!(ara(&s, "printn"), vec![0]);
    }

    #[test]
    fn tam_eslesme_once_gelir() {
        let s = vec![
            terim("fn (fonksiyon)", &["fn"]),
            terim("main", &["fn main"]),
        ];
        assert_eq!(ara(&s, "main")[0], 1);
    }

    #[test]
    fn buyuk_noktali_i_ve_sapkali_harfler_dogru_sadelesir() {
        assert_eq!(sadelestir("İNDEKS"), "indeks");
        assert_eq!(sadelestir("ISI"), "isi");
        assert_eq!(sadelestir("ısı"), "isi");
        assert_eq!(sadelestir("hâlâ"), "hala");
        assert_eq!(sadelestir("kâğıt"), "kagit");
    }

    #[test]
    fn kisa_baglac_ve_alt_dize_gurultusu_engellenir() {
        let s = vec![
            terim("if, loop, while ve for", &["if", "for"]),
            terim("f64, bool ve char", &["float"]),
        ];
        // "format" araması "for" yüzünden döngülere eşleşmemeli
        assert!(ara(&s, "format").is_empty());
        // "ver" araması "ve" bağlacı yüzünden ilgisiz başlıklara eşleşmemeli
        assert!(ara(&s, "ver").is_empty());
    }
}
