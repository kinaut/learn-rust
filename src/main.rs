//! Rust'ı Yaparak Öğren — terminal içinde gerçek `rustc` derleyicisiyle uygulamalı Rust eğitmeni.

mod app;
mod arama;
mod derleyici;
mod hata;
mod icerik;
mod ilerleme;
mod kuyruk;
mod ui;

use std::path::PathBuf;
use std::time::Duration;

use crossterm::event::{self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyEventKind};
use crossterm::execute;

const YARDIM: &str = "\
rust-ogrenme — Learn Rust by doing, right in your terminal.

USAGE:
    rust-ogrenme [OPTIONS]

OPTIONS:
    --lang <code>        Content language (default: tr)
    --lesson <n>         Jump to 0-based lesson number <n> (0 = first lesson)
    --reset              Reset saved progress for the selected language
    --content <dir>      Load content from a directory instead of the built-in copy
                         (useful while writing lessons; point it at the `locales` folder)
    --list-langs         List available languages
    -h, --help           Print help
    -V, --version        Print version
";

struct Ayarlar {
    dil: Option<String>,
    ders: Option<usize>,
    sifirla: bool,
    kaynak: icerik::Kaynak,
    dilleri_listele: bool,
}

fn argumanlari_coz<I: Iterator<Item = String>>(mut args: I) -> Result<Option<Ayarlar>, String> {
    let mut a = Ayarlar {
        dil: None,
        ders: None,
        sifirla: false,
        kaynak: icerik::Kaynak::Gomulu,
        dilleri_listele: false,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{YARDIM}");
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("rust-ogrenme {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            "--lang" => {
                let kod = args
                    .next()
                    .ok_or("--lang requires a value, e.g. --lang tr")?;
                if !icerik::gecerli_dil_kodu_mu(&kod) {
                    return Err(format!("invalid language code '{kod}'"));
                }
                a.dil = Some(kod);
            }
            "--lesson" => {
                let v = args
                    .next()
                    .ok_or("--lesson requires a number, e.g. --lesson 2")?;
                a.ders =
                    Some(v.parse().map_err(|_| {
                        format!("--lesson: '{v}' is not a valid non-negative number")
                    })?);
            }
            "--reset" => a.sifirla = true,
            "--content" => {
                let v = args.next().ok_or("--content requires a directory path")?;
                a.kaynak = icerik::Kaynak::Dizin(PathBuf::from(v));
            }
            "--list-langs" => a.dilleri_listele = true,
            diger => return Err(format!("unknown option '{diger}' (see --help)")),
        }
    }
    Ok(Some(a))
}

fn dil_gorunen_adi(kod: &str) -> String {
    match kod {
        "tr" => "Türkçe (tr)".to_string(),
        "en" => "English (en)".to_string(),
        diger => diger.to_uppercase(),
    }
}

enum DilSecimOlayi {
    Devam,
    Secildi(String),
    Iptal,
}

fn dil_secim_tusu(
    diller: &[String],
    secili: &mut usize,
    tus: crossterm::event::KeyEvent,
) -> DilSecimOlayi {
    use crossterm::event::{KeyCode, KeyModifiers};
    let ctrl =
        tus.modifiers.contains(KeyModifiers::CONTROL) && !tus.modifiers.contains(KeyModifiers::ALT);
    if ctrl
        && matches!(
            tus.code,
            KeyCode::Char('c') | KeyCode::Char('C') | KeyCode::Char('q') | KeyCode::Char('Q')
        )
    {
        return DilSecimOlayi::Iptal;
    }
    match tus.code {
        KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('Q') => DilSecimOlayi::Iptal,
        KeyCode::Up => {
            *secili = secili.saturating_sub(1);
            DilSecimOlayi::Devam
        }
        KeyCode::Down => {
            if !diller.is_empty() {
                *secili = (*secili + 1).min(diller.len() - 1);
            }
            DilSecimOlayi::Devam
        }
        KeyCode::Char(c) if c.is_ascii_digit() => {
            let k = c.to_digit(10).unwrap() as usize;
            if k >= 1 && k <= diller.len() {
                *secili = k - 1;
                return DilSecimOlayi::Secildi(diller[k - 1].clone());
            }
            DilSecimOlayi::Devam
        }
        KeyCode::Enter => {
            if let Some(kod) = diller.get(*secili) {
                DilSecimOlayi::Secildi(kod.clone())
            } else {
                DilSecimOlayi::Iptal
            }
        }
        _ => DilSecimOlayi::Devam,
    }
}

fn dil_secici_ciz(f: &mut ratatui::Frame, diller: &[String], secili: usize) {
    use ratatui::layout::{Alignment, Constraint, Direction, Layout};
    use ratatui::style::{Color, Modifier, Style};
    use ratatui::text::{Line, Span};
    use ratatui::widgets::{Block, BorderType, Borders, Paragraph, Wrap};

    let alan = f.area();
    if alan.width < 32 || alan.height < 8 {
        f.render_widget(
            Paragraph::new("Select language (↑↓ / Enter)").wrap(Wrap { trim: true }),
            alan,
        );
        return;
    }

    let kutu_gen = 58.min(alan.width.saturating_sub(2));
    let kutu_yuk = ((diller.len() as u16) + 9).min(alan.height.saturating_sub(2));
    let dikey = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(kutu_yuk),
            Constraint::Min(0),
        ])
        .split(alan);
    let yatay = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(kutu_gen),
            Constraint::Min(0),
        ])
        .split(dikey[1]);

    let vurgu = Color::Rgb(247, 76, 0);
    let altin = Color::Rgb(215, 153, 33);
    let mut satirlar = vec![
        Line::from(Span::styled(
            "🦀 Learn Rust by Doing / Rust'ı Yaparak Öğren",
            Style::default().fg(vurgu).add_modifier(Modifier::BOLD),
        )),
        Line::default(),
        Line::from(Span::styled(
            "Choose your language / Dilinizi seçin:",
            Style::default().fg(Color::Reset),
        )),
        Line::default(),
    ];

    for (i, kod) in diller.iter().enumerate() {
        let aktif = i == secili;
        let isaret = if aktif { "▸" } else { " " };
        let stil = if aktif {
            Style::default()
                .fg(altin)
                .add_modifier(Modifier::BOLD | Modifier::REVERSED)
        } else {
            Style::default().fg(Color::Reset)
        };
        satirlar.push(Line::from(Span::styled(
            format!("  {isaret} {}) {}  ", i + 1, dil_gorunen_adi(kod)),
            stil,
        )));
    }

    satirlar.push(Line::default());
    satirlar.push(Line::from(Span::styled(
        "[↑↓ / 1-2] Select / Seç · [Enter] Start / Başla · [q] Quit",
        Style::default().fg(Color::DarkGray),
    )));

    let blok = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(vurgu))
        .title(Span::styled(
            " Language / Dil ",
            Style::default().fg(vurgu).add_modifier(Modifier::BOLD),
        ));

    f.render_widget(
        Paragraph::new(satirlar)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: false })
            .block(blok),
        yatay[1],
    );
}

fn dil_sec_ekrani(
    terminal: &mut ratatui::DefaultTerminal,
    diller: &[String],
) -> std::io::Result<Option<String>> {
    let mut secili = diller.iter().position(|d| d == "tr").unwrap_or(0);
    loop {
        terminal.draw(|f| dil_secici_ciz(f, diller, secili))?;
        if let Event::Key(tus) = event::read()?
            && matches!(tus.kind, KeyEventKind::Press | KeyEventKind::Repeat)
        {
            match dil_secim_tusu(diller, &mut secili, tus) {
                DilSecimOlayi::Devam => {}
                DilSecimOlayi::Secildi(kod) => return Ok(Some(kod)),
                DilSecimOlayi::Iptal => return Ok(None),
            }
        }
    }
}

/// Terminal durumunu (BracketedPaste + Raw Mode + AlternateScreen) normal çıkışta ve
/// panik durumunda mutlaka geri yükleyen RAII muhafızı.
struct TerminalMuhafizi {
    terminal: ratatui::DefaultTerminal,
}

impl TerminalMuhafizi {
    fn baslat() -> Self {
        let terminal = ratatui::init();
        let onceki_kanca = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |bilgi| {
            let _ = execute!(std::io::stdout(), DisableBracketedPaste);
            ratatui::restore();
            onceki_kanca(bilgi);
        }));
        let _ = execute!(std::io::stdout(), EnableBracketedPaste);
        Self { terminal }
    }
}

impl Drop for TerminalMuhafizi {
    fn drop(&mut self) {
        let _ = execute!(std::io::stdout(), DisableBracketedPaste);
        ratatui::restore();
    }
}

fn main() {
    let ayarlar = match argumanlari_coz(std::env::args().skip(1)) {
        Ok(Some(a)) => a,
        Ok(None) => return,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(2);
        }
    };

    let mevcut_diller = ayarlar.kaynak.diller();
    if ayarlar.dilleri_listele {
        for d in &mevcut_diller {
            println!("{d}");
        }
        return;
    }

    if ayarlar.sifirla && ayarlar.dil.is_none() {
        ilerleme::kayitli_dil_sifirla();
    }

    // Dil seçimi: --lang verilmişse doğrudan kullan; yoksa kayıtlı tercihe bak;
    // ilk açılışta (birden fazla dil varsa) tek seferlik interaktif dil seçim ekranını aç.
    let mut muhafiz_opt: Option<TerminalMuhafizi> = None;
    let dil = if let Some(verilen) = ayarlar.dil.clone() {
        verilen
    } else if let Some(kayitli) = ilerleme::kayitli_dil_yukle()
        && mevcut_diller.contains(&kayitli)
    {
        kayitli
    } else if mevcut_diller.len() == 1 {
        mevcut_diller[0].clone()
    } else if mevcut_diller.len() > 1 {
        let mut m = TerminalMuhafizi::baslat();
        let secim = match dil_sec_ekrani(&mut m.terminal, &mevcut_diller) {
            Ok(Some(kod)) => kod,
            Ok(None) => return,
            Err(e) => {
                drop(m);
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        };
        ilerleme::kayitli_dil_kaydet(&secim);
        muhafiz_opt = Some(m);
        secim
    } else {
        "tr".to_string()
    };

    if ayarlar.sifirla {
        ilerleme::sifirla(&dil);
    }

    let icerik = match icerik::yukle(&ayarlar.kaynak, &dil) {
        Ok(i) => i,
        Err(e) => {
            drop(muhafiz_opt);
            eprintln!("error: content could not be loaded:\n{e}");
            std::process::exit(1);
        }
    };

    if let Some(hedef) = ayarlar.ders
        && hedef >= icerik.dersler.len()
    {
        drop(muhafiz_opt);
        eprintln!(
            "error: lesson {hedef} out of range (available lessons: 0..{})",
            icerik.dersler.len() - 1
        );
        std::process::exit(2);
    }

    let (kayitli, bozuk_yedek) = if !ayarlar.sifirla {
        match ilerleme::yukle(&dil) {
            ilerleme::YuklemeDurumu::Yuklendi(k) => (Some(k), None),
            ilerleme::YuklemeDurumu::Yok => (None, None),
            ilerleme::YuklemeDurumu::BozukYedeklendi(yol) => (None, Some(yol)),
        }
    } else {
        (None, None)
    };

    let mut app = app::App::yeni(icerik, ayarlar.ders, kayitli);
    if let Some(yedek) = bozuk_yedek {
        app.bildirim = Some(
            app.icerik
                .ui("ilerleme_bozuk_yedek")
                .replace("{yol}", &yedek.display().to_string()),
        );
    }
    app.rustc_kontrol_uyarisi();

    let sonuc = {
        let mut muhafiz = muhafiz_opt.unwrap_or_else(TerminalMuhafizi::baslat);
        dongu(&mut muhafiz.terminal, &mut app, &dil, true)
    };

    ilerleme::kaydet(&dil, &app.kuyruk);
    if let Err(e) = sonuc {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn dongu(
    terminal: &mut ratatui::DefaultTerminal,
    app: &mut app::App,
    dil: &str,
    kaydet: bool,
) -> std::io::Result<()> {
    while !app.cikis {
        terminal.draw(|f| ui::ciz(f, app))?;

        if app.derleme_bekliyor {
            app.bekleyen_derlemeyi_yap();
            if kaydet {
                ilerleme::kaydet(dil, &app.kuyruk);
            }
            // Derleme sırasında biriken tuşları temizle ama Ctrl+C / Ctrl+Q çıkış isteğini koru!
            while event::poll(Duration::from_millis(0))? {
                if let Event::Key(tus) = event::read()?
                    && tus.kind == KeyEventKind::Press
                    && tus
                        .modifiers
                        .contains(crossterm::event::KeyModifiers::CONTROL)
                    && !tus.modifiers.contains(crossterm::event::KeyModifiers::ALT)
                    && matches!(
                        tus.code,
                        crossterm::event::KeyCode::Char('c')
                            | crossterm::event::KeyCode::Char('C')
                            | crossterm::event::KeyCode::Char('q')
                            | crossterm::event::KeyCode::Char('Q')
                    )
                {
                    app.cikis = true;
                }
            }
            continue;
        }

        match event::read()? {
            Event::Key(tus) if matches!(tus.kind, KeyEventKind::Press | KeyEventKind::Repeat) => {
                let onceki = (
                    app.kuyruk.konum,
                    app.kuyruk.tamamlanan_sayisi(),
                    app.kuyruk.ogeler.len(),
                );
                app.tus(tus);
                let simdi = (
                    app.kuyruk.konum,
                    app.kuyruk.tamamlanan_sayisi(),
                    app.kuyruk.ogeler.len(),
                );
                if kaydet && simdi != onceki {
                    ilerleme::kaydet(dil, &app.kuyruk);
                }
            }
            Event::Paste(metin) => {
                app.yapistir(&metin);
            }
            Event::Resize(_, _) => {
                // Sonraki turda terminal.draw yeni boyuta göre yeniden çizer
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod entegrasyon_testleri {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn tus_bas(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn guvenli_dil_ve_ders_argumanlari_dogrulanir() {
        assert!(argumanlari_coz(["--lang", "../etc"].into_iter().map(String::from)).is_err());
        assert!(argumanlari_coz(["--lang", "tr/.."].into_iter().map(String::from)).is_err());
        assert!(argumanlari_coz(["--lesson", "-1"].into_iter().map(String::from)).is_err());
        assert!(argumanlari_coz(["--lang", "tr"].into_iter().map(String::from)).is_ok());
    }

    #[test]
    fn sozluk_ders_basliklari_gercek_derslerle_birebir_eslesir() {
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let ders_basliklari: Vec<&str> = icerik.dersler.iter().map(|d| d.baslik.as_str()).collect();
        for terim in &icerik.sozluk {
            if let Some(d) = &terim.ders {
                assert!(
                    ders_basliklari.contains(&d.as_str()),
                    "Sözlükteki '{}' teriminin ders alanı ('{d}') hiçbir ders başlığıyla eşleşmiyor!",
                    terim.ad
                );
            }
        }
    }

    #[test]
    fn ui_anahtarlari_kod_ve_toml_arasinda_eksiksiz_tutarli() {
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let zorunlu_anahtarlar = [
            "uygulama_adi",
            "kucuk_ekran_uyari",
            "ilerleme_etiketi",
            "yol_haritasi",
            "ders_sec_baslik",
            "ilgili_ders",
            "terminal_baslik",
            "arama_baslik",
            "arama_ipucu",
            "arama_sonuc_yok",
            "arama_eklendi",
            "arama_zaten_var",
            "kisa_tekrar",
            "gorev",
            "kod_alani",
            "kod_alani_coklu",
            "cikti",
            "cikti_bekliyor_ipucu",
            "derleyici_mesaji",
            "hata_rehberi",
            "neden_baslik",
            "cozum_baslik",
            "cozum_gizli",
            "tab_once_calistir",
            "kod_sifirlandi",
            "kod_kaydedildi",
            "kod_kayit_hatasi",
            "rustc_acilis_uyarisi",
            "ilerleme_bozuk_yedek",
            "coklu_hata_notu",
            "tek_hata_ilerleme",
            "derleniyor",
            "basarili",
            "esnek_basarili",
            "cikti_beklenmedik",
            "beklenen",
            "devam_et",
            "dogru_cevap",
            "yanlis_cevap",
            "komut_istem",
            "komut_calisti",
            "tus_anlatim",
            "tus_secim",
            "tus_kod",
            "tus_komut",
            "tus_arama",
            "tus_ders_sec",
            "tus_bitti",
            "bitis",
            "sistem_rustc_yok",
            "sistem_derleme_zaman_asimi",
            "sistem_dosya_hatasi",
            "sistem_calistirma_hatasi",
            "cikti_kisaltildi",
            "zaman_asimi_etiketi",
            "genel_neden_yok",
            "genel_cozum_yok",
            "cikti_neden_varsayilan",
            "cikti_cozum_varsayilan",
            "cikti_bos_neden",
            "cikti_bos_cozum",
            "zaman_asimi_neden",
            "zaman_asimi_cozum",
            "calisma_hatasi_neden",
            "calisma_hatasi_cozum",
        ];
        for anahtar in zorunlu_anahtarlar {
            assert!(
                icerik.ui.contains_key(anahtar),
                "ui.toml içinde '{anahtar}' anahtarı eksik!"
            );
        }
        assert_eq!(
            icerik.ui.len(),
            zorunlu_anahtarlar.len(),
            "ui.toml içinde kullanılmayan ölü anahtar var!"
        );
    }

    #[test]
    fn dogru_cikti_basip_panikleyen_kod_uygulamada_reddedilir() {
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let mut app = app::App::yeni(icerik, Some(2), None);
        while !matches!(app.durum, app::AdimDurumu::Kod { .. }) {
            app.tus(tus_bas(KeyCode::Enter));
        }

        satira_yaz(
            &mut app,
            "    println!(\"Merhaba, Rust!\"); panic!(\"hata\");",
        );
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        assert!(
            matches!(
                app.durum,
                app::AdimDurumu::Kod {
                    sonuc: Some(app::KodSonucu::CiktiYanlis { .. }),
                    ..
                }
            ),
            "Panikleyen kod beklenen metni bassa bile ASLA Basarili sayılmamalı!"
        );
    }

    #[test]
    fn uzun_satir_yatay_kaydirma_yapistirma_ve_ders_secici_calisir() {
        // 110 karakterlik bir kod satırı 50 kolonluk dar pencerede yatay kaymalı
        let uzun: Vec<char> =
            "    let aktif_toplam: u32 = liste.iter().filter(|s| s.aktif_mi()).map(|s| s.son_tutar()).sum();"
                .chars()
                .collect();
        let (gorunen, imlec_x) = ui::yatay_dilimle(&uzun, uzun.len(), 50);
        assert!(gorunen.ends_with(".sum();"));
        assert!(imlec_x < 50);

        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let mut app = app::App::yeni(icerik, Some(2), None);
        while !matches!(app.durum, app::AdimDurumu::Kod { .. }) {
            app.tus(tus_bas(KeyCode::Enter));
        }

        // Sonunda \n olan yapıştırma işlemi derlemeyi tetiklememeli!
        app.yapistir("println!(\"Merhaba, Rust!\");\r\n");
        assert!(!app.derleme_bekliyor);

        // Ctrl+L ile TUI içinden Ders 9'a atlama
        app.tus(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::CONTROL));
        assert!(app.ders_secici.is_some());
        for _ in 0..7 {
            app.tus(tus_bas(KeyCode::Down));
        }
        app.tus(tus_bas(KeyCode::Enter));
        assert_eq!(app.kuyruk.simdiki_ders(), 9);
    }

    #[test]
    fn tum_24_ders_ara_dersler_ve_sik_dagilimi_dengeli_ve_hatasiz_dogrulanir() {
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr")
            .expect("Gömülü Türkçe içerik hatasız yüklenmeli");
        assert_eq!(icerik.dersler.len(), 24, "00..23 arası 24 ders olmalı");
        let ara_ders_sayisi = icerik.dersler.iter().filter(|d| d.ara_ders).count();
        assert_eq!(
            ara_ders_sayisi, 8,
            "5 Ara Ders + Hata Avı + Boşluk Doldurma + Bitirme Projesi = 8 atölye olmalı"
        );
        assert!(icerik.sozluk.len() >= 40, "Sözlükte en az 40 kavram olmalı");
        assert!(
            icerik.genel_hatalar.len() >= 22,
            "Genel hata rehberi eksiksiz olmalı"
        );

        let mut sik_sayaci = [0usize; 4];
        let mut ard_arda_ayni = 1usize;
        let mut son_dogru = 0usize;

        for (di, ders) in icerik.dersler.iter().enumerate() {
            assert!(!ders.baslik.trim().is_empty(), "Ders {di} başlığı boş");
            for (ai, adim) in ders.adimlar.iter().enumerate() {
                if let icerik::Adim::Secim {
                    secenekler,
                    dogru,
                    yanlis,
                    ..
                } = adim
                {
                    sik_sayaci[*dogru] += 1;
                    if *dogru == son_dogru {
                        ard_arda_ayni += 1;
                        assert!(
                            ard_arda_ayni <= 2,
                            "Ders {di} Adım {ai}: üst üste 3 kez aynı şık ({dogru}) doğru olamaz!"
                        );
                    } else {
                        son_dogru = *dogru;
                        ard_arda_ayni = 1;
                    }
                    for k in 1..=secenekler.len() {
                        if k != *dogru {
                            assert!(
                                yanlis
                                    .get(&k.to_string())
                                    .is_some_and(|m| !m.trim().is_empty()),
                                "Ders {di} Adım {ai}: {k}. yanlış seçenek için açıklama eksik"
                            );
                        }
                    }
                }
            }
        }

        assert!(
            sik_sayaci[1] >= 6 && sik_sayaci[2] >= 6 && sik_sayaci[3] >= 6,
            "Şık dağılımı dengesiz: 1={}, 2={}, 3={}",
            sik_sayaci[1],
            sik_sayaci[2],
            sik_sayaci[3]
        );
    }

    #[test]
    fn arama_cubugu_kisa_tekrari_araya_ekler_ve_tum_ekran_boyutlarinda_cizilir() {
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let mut app = app::App::yeni(icerik, None, None);

        app.tus(tus_bas(KeyCode::Char('/')));
        for c in "Option".chars() {
            app.tus(tus_bas(KeyCode::Char(c)));
        }
        assert!(!app.arama.as_ref().unwrap().sonuclar.is_empty());

        app.tus(tus_bas(KeyCode::Enter));
        assert!(app.arama.is_none());
        assert!(matches!(
            app.kuyruk.ogeler[1].tur,
            kuyruk::Tur::Tekrar { .. }
        ));

        app.tus(tus_bas(KeyCode::Enter));
        assert!(matches!(app.gorunum(), app::Gorunum::Tekrar { .. }));

        for (w, h) in [(120, 36), (80, 24), (30, 8), (10, 5), (1, 1)] {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            terminal.draw(|f| ui::ciz(f, &app)).unwrap();
        }
    }

    #[test]
    fn tab_kontrol_t_ve_ctrl_r_sifirlama_hatasiz_calisir() {
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let mut app = app::App::yeni(icerik, Some(9), None);
        while !matches!(app.durum, app::AdimDurumu::Kod { .. }) {
            app.tus(tus_bas(KeyCode::Enter));
        }

        let baslangic_satiri: String = match &app.durum {
            app::AdimDurumu::Kod { satirlar, .. } => satirlar
                .iter()
                .find(|s| s.duzenlenebilir)
                .unwrap()
                .metin
                .iter()
                .collect(),
            _ => unreachable!(),
        };

        app.tus(tus_bas(KeyCode::Char('\t')));
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        app.tus(tus_bas(KeyCode::Char('\t')));

        match &app.durum {
            app::AdimDurumu::Kod {
                satirlar,
                cozum_acik,
                ..
            } => {
                let son_satir: String = satirlar
                    .iter()
                    .find(|s| s.duzenlenebilir)
                    .unwrap()
                    .metin
                    .iter()
                    .collect();
                assert_eq!(baslangic_satiri, son_satir);
                assert!(*cozum_acik);
            }
            _ => panic!("Kod adımında olmalıydık"),
        }

        app.tus(tus_bas(KeyCode::Char('X')));
        app.tus(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL));
        if let app::AdimDurumu::Kod {
            satirlar, sonuc, ..
        } = &app.durum
        {
            let sifirlanan: String = satirlar
                .iter()
                .find(|s| s.duzenlenebilir)
                .unwrap()
                .metin
                .iter()
                .collect();
            assert_eq!(baslangic_satiri, sifirlanan);
            assert!(sonuc.is_none());
        }
    }

    fn satira_yaz(app: &mut app::App, metin: &str) {
        // İki kez Home ile 0. sütuna git ve satırı temizleyip harf harf yaz
        app.tus(tus_bas(KeyCode::Home));
        app.tus(tus_bas(KeyCode::Home));
        for _ in 0..200 {
            app.tus(tus_bas(KeyCode::Delete));
        }
        for c in metin.chars() {
            app.tus(tus_bas(KeyCode::Char(c)));
        }
    }

    #[test]
    fn insan_simulasyonu_bazen_hata_yapip_duzelterek_tum_24_dersi_bastan_sona_bitirir() {
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let mut app = app::App::yeni(icerik, None, None);
        let mut terminal = Terminal::new(TestBackend::new(125, 38)).unwrap();

        // Tüm 24 dersteki 54 kod egzersizinin doğru satırları:
        let cozumler: &[(usize, usize, &[&str])] = &[
            (2, 0, &["    println!(\"Merhaba, Rust!\");"]),
            (2, 1, &["fn main() {"]),
            (
                2,
                2,
                &[
                    "    println!(\"Takip başlıyor\");",
                    "    println!(\"{} günde {} adım!\", 7, 10000);",
                ],
            ),
            (3, 0, &["    let seviye = 3;"]),
            (3, 1, &["    let mut enerji = 50;", "    enerji = 90;"]),
            (
                3,
                2,
                &[
                    "const BONUS: i32 = 10;",
                    "    let girdi = girdi.len() as i32 + BONUS;",
                ],
            ),
            (
                4,
                0,
                &[
                    "    let fiyat: u32 = 150;",
                    "    let indirimde: bool = true;",
                ],
            ),
            (4, 1, &["    let secilen = renkler[1];"]),
            (
                4,
                2,
                &[
                    "    let (isim, hiz) = oyuncu;",
                    "    let yeni_hiz = hiz + 0.5;",
                ],
            ),
            (
                5,
                0,
                &[
                    "    let mut toplam_olcum: u32 = 0;",
                    "    let sicaklik = 28;",
                ],
            ),
            (
                5,
                1,
                &[
                    "    let esya_adi = envanter[1].0;",
                    "    let adet = envanter[1].1;",
                ],
            ),
            (6, 0, &["    x * 2"]),
            (6, 1, &["fn topla(a: i32, b: i32) -> i32 {"]),
            (
                6,
                2,
                &[
                    "    kenar_toplami * 2",
                    "    let cevre = cevre_hesapla(4, 6);",
                ],
            ),
            (7, 0, &["    if hiz > 90 {"]),
            (7, 1, &["    for n in 1..=4 {"]),
            (7, 2, &["            break sayac * 10;"]),
            (8, 0, &["        if puan >= BARAJ {", "    gecen_sayisi"]),
            (8, 1, &["        45"]),
            (9, 0, &["    let mesaj2 = mesaj1.clone();"]),
            (9, 1, &["    yazdir(isim.clone());"]),
            (9, 2, &["    ad", "    let oyuncu = unvan_ekle(oyuncu);"]),
            (10, 0, &["    uzunluk_yazdir(&kitap);"]),
            (
                10,
                1,
                &[
                    "fn unlem_ekle(metin: &mut String) {",
                    "    unlem_ekle(&mut duyuru);",
                ],
            ),
            (
                10,
                2,
                &[
                    "    let ulke: &str = &bolge_kodu[0..2];",
                    "    let sehir: &str = &bolge_kodu[6..9];",
                ],
            ),
            (
                11,
                0,
                &[
                    "fn satir_ekle(rapor: &mut String, yeni: &str) {",
                    "            satir_ekle(&mut rapor, kayit);",
                ],
            ),
            (
                11,
                1,
                &[
                    "    println!(\"Etiket: {etiket}\");",
                    "    metin.push_str(\" Harika!\");",
                ],
            ),
            (12, 0, &["    let alan = kutu.genislik * kutu.yukseklik;"]),
            (12, 1, &["    fn artir(&mut self) {"]),
            (
                12,
                2,
                &[
                    "        Self { genislik: boyut, yukseklik: boyut }",
                    "    let k = Dikdortgen::kare(6);",
                ],
            ),
            (13, 0, &["        None => println!(\"Değer yok\"),"]),
            (
                13,
                1,
                &["        Komut::Kosma(hiz) => println!(\"Hız: {hiz}\"),"],
            ),
            (
                13,
                2,
                &[
                    "        Some(bolunen / bolen)",
                    "    if let Some(sonuc) = guvenli_bol(20, 4) {",
                ],
            ),
            (
                14,
                0,
                &[
                    "        match &self.odunc_alan {",
                    "            None => println!(\"{} -> Şu an rafta\", self.ad),",
                ],
            ),
            (
                14,
                1,
                &[
                    "            Islem::Cek(miktar) => if self.bakiye >= miktar { self.bakiye -= miktar; },",
                ],
            ),
            (15, 0, &["    sepet.push(\"Süt\");"]),
            (15, 1, &["    stok.insert(\"Defter\", 30);"]),
            (15, 2, &["        *puan += 5;"]),
            (
                16,
                0,
                &["        Err(hata) => println!(\"Sayıya çevrilemedi: {hata}\"),"],
            ),
            (16, 1, &["    let s2: i32 = b.parse()?;"]),
            (16, 2, &["        Ok(yas)"]),
            (17, 0, &["    fn ses(&self) -> &str { \"Miyav!\" }"]),
            (
                17,
                1,
                &["fn ilk_gelen<'a>(a: &'a str, b: &'a str) -> &'a str {"],
            ),
            (17, 2, &["struct Paket<T> {", "    deger: T,"]),
            (18, 0, &["        .map(|x| x * 2)"]),
            (18, 1, &["    fiyat - indirim"]),
            (18, 2, &["        .filter(|&n| n >= 50)"]),
            (
                19,
                0,
                &[
                    "        let sayi: u32 = parca.parse()?;",
                    "    Ok(temiz_liste)",
                ],
            ),
            (
                19,
                1,
                &[
                    "        .filter(|u| u.stokta)",
                    "        .map(|u| u.son_fiyat())",
                ],
            ),
            (20, 0, &["    pub fn kare(x: i32) -> i32 {"]),
            (20, 1, &["use araclar::metin::buyuk_baslik;"]),
            // Ders 21: Sıralı Hata Avı (5 gerçek sıralı hata: E0004, E0603, E0308 x2, E0384)
            (
                21,
                0,
                &[
                    "                Tur::Bilim => \"Bilim\",",
                    "    pub fn ceza_hesapla(gun: u32) -> u32 {",
                    "        gun * GUNLUK_CEZA",
                    "    let toplam_kitap = raf_sayisi(&arsiv);",
                    "    let mut geciken_sayisi = 0;",
                ],
            ),
            // Ders 22: Boşluk Doldurma Atölyesi
            (
                22,
                0,
                &[
                    "    pub const HEDEF_NEM: u32 = 50;",
                    "    pub trait Rapor {",
                    "        fn durum_metni(&self) -> String {",
                    "                None => \"Normal\",",
                    "        let deger: u32 = ham.parse()?;",
                    "        .map(|s| s.nem).sum();",
                ],
            ),
            // Ders 23: Büyük Bitirme Projesi
            (
                23,
                0,
                &[
                    "    pub const EK_UCRET: u32 = 25;",
                    "                Durum::Yolda(il) => format!(\"{} -> Yolda ({il})\", self.kod),",
                    "    pub fn sehir_bul<'a>(harita: &'a HashMap<&str, &str>, plaka: &str) -> Option<&'a str> {",
                    "        let tutar: u32 = tutar_metni.parse()?;",
                    "    let aktif_toplam: u32 = liste.iter().filter(|s| s.aktif_mi()).map(|s| s.son_tutar()).sum();",
                    "    Ok(aktif_toplam)",
                ],
            ),
        ];
        assert_eq!(cozumler.len(), 54, "Toplam 54 kod alıştırması olmalı");

        let mut ders_kod_sayaci = [0usize; 24];
        let mut cozulen_kod_sayisi = 0usize;

        loop {
            terminal.draw(|f| ui::ciz(f, &app)).unwrap();
            let konum_once = app.kuyruk.konum;
            let ders_no = app.kuyruk.simdiki_ders();

            match app.gorunum() {
                app::Gorunum::Tekrar { .. } | app::Gorunum::Adim(icerik::Adim::Anlatim { .. }) => {
                    if ders_no == 4 && konum_once == 20 {
                        app.tus(tus_bas(KeyCode::Char('/')));
                        for c in "shadowing".chars() {
                            app.tus(tus_bas(KeyCode::Char(c)));
                        }
                        app.tus(tus_bas(KeyCode::Enter));
                    }
                    app.tus(tus_bas(KeyCode::Enter));
                }
                app::Gorunum::Adim(icerik::Adim::Secim {
                    dogru, secenekler, ..
                }) => {
                    let dogru_no = *dogru;
                    let yanlis_no = if dogru_no == 1 { 2 } else { 1 };
                    assert!(yanlis_no <= secenekler.len());

                    let yanlis_karakter = char::from_digit(yanlis_no as u32, 10).unwrap();
                    app.tus(tus_bas(KeyCode::Char(yanlis_karakter)));
                    assert_eq!(app.kuyruk.konum, konum_once);

                    let dogru_karakter = char::from_digit(dogru_no as u32, 10).unwrap();
                    app.tus(tus_bas(KeyCode::Char(dogru_karakter)));
                    app.tus(tus_bas(KeyCode::Enter));
                }
                app::Gorunum::Adim(icerik::Adim::Komut { kabul, .. }) => {
                    let dogru_komut = format!("PS> {}", kabul[0]);
                    satira_yaz(&mut app, "yanlis_komut --deneme");
                    app.tus(tus_bas(KeyCode::Enter));
                    app.tus(tus_bas(KeyCode::Tab));
                    terminal.draw(|f| ui::ciz(f, &app)).unwrap();

                    satira_yaz(&mut app, &dogru_komut);
                    app.tus(tus_bas(KeyCode::Enter));
                    app.tus(tus_bas(KeyCode::Enter));
                }
                app::Gorunum::Adim(icerik::Adim::Kod { .. }) => {
                    let kod_sirasi = ders_kod_sayaci[ders_no];
                    ders_kod_sayaci[ders_no] += 1;
                    cozulen_kod_sayisi += 1;

                    if ders_no == 2 && kod_sirasi == 0 {
                        app.tus(tus_bas(KeyCode::Enter));
                        app.bekleyen_derlemeyi_yap();
                        satira_yaz(&mut app, "    println!('Merhaba, Rust!');");
                        app.tus(tus_bas(KeyCode::Enter));
                        app.bekleyen_derlemeyi_yap();
                        app.tus(tus_bas(KeyCode::Char('\t')));
                        terminal.draw(|f| ui::ciz(f, &app)).unwrap();
                    }

                    let (_, _, satir_cozumleri) = cozumler
                        .iter()
                        .find(|(d, k, _)| *d == ders_no && *k == kod_sirasi)
                        .unwrap();

                    for _ in 0..10 {
                        app.tus(tus_bas(KeyCode::Up));
                    }
                    for (idx, cozum_satiri) in satir_cozumleri.iter().enumerate() {
                        if idx > 0 {
                            app.tus(tus_bas(KeyCode::Down));
                        }
                        satira_yaz(&mut app, cozum_satiri);
                    }
                    app.tus(tus_bas(KeyCode::Enter));
                    app.bekleyen_derlemeyi_yap();

                    assert!(
                        matches!(
                            app.durum,
                            app::AdimDurumu::Kod {
                                sonuc: Some(app::KodSonucu::Basarili { .. }),
                                ..
                            }
                        ),
                        "Ders {ders_no} Kod {kod_sirasi} başarılı olmalıydı"
                    );
                    terminal.draw(|f| ui::ciz(f, &app)).unwrap();
                    app.tus(tus_bas(KeyCode::Enter));
                }
            }

            if app.kuyruk.konum == konum_once && app.kuyruk.simdiki().tamam {
                break;
            }
        }

        assert_eq!(cozulen_kod_sayisi, 54);
        assert!(app.kuyruk.ogeler.iter().all(|d| d.tamam));
    }

    #[test]
    fn insan_denemesi_1_sifirdan_baslayan_acemi() {
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let genel_yok = icerik.ui("genel_neden_yok").to_string();
        let mut app = app::App::yeni(icerik, Some(1), None);

        // 1) Ders 1 Komut: yanlış küçük harfli `-v` reddedilmeli, `RUSTC --version` kabul edilmeli
        while !matches!(app.durum, app::AdimDurumu::Komut { .. }) {
            app.tus(tus_bas(KeyCode::Enter));
        }
        satira_yaz(&mut app, "rustc -v");
        app.tus(tus_bas(KeyCode::Enter));
        assert!(matches!(
            app.durum,
            app::AdimDurumu::Komut {
                sonuc: Some(app::KomutSonucu::Yanlis),
                ..
            }
        ));
        app.tus(tus_bas(KeyCode::Tab));
        satira_yaz(&mut app, "RUSTC --version");
        app.tus(tus_bas(KeyCode::Enter));
        assert!(matches!(
            app.durum,
            app::AdimDurumu::Komut {
                sonuc: Some(app::KomutSonucu::Basarili { .. }),
                ..
            }
        ));

        // 2) Ders 2 Adım 4: `!` unutunca E0423 rehberi çıkmalı, sonra küçük harfle "merhaba rust" esnek geçmeli
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let mut app = app::App::yeni(icerik, Some(2), None);
        while !matches!(app.durum, app::AdimDurumu::Kod { .. }) {
            app.tus(tus_bas(KeyCode::Enter));
        }
        satira_yaz(&mut app, "    println(\"Merhaba, Rust!\");");
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        if let app::AdimDurumu::Kod {
            sonuc: Some(app::KodSonucu::Hata { neden, .. }),
            ..
        } = &app.durum
        {
            assert_ne!(neden.trim(), genel_yok.trim());
        } else {
            panic!("E0423 bekleniyordu");
        }
        satira_yaz(&mut app, "    println!(\"merhaba rust\");");
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        assert!(matches!(
            app.durum,
            app::AdimDurumu::Kod {
                sonuc: Some(app::KodSonucu::Basarili {
                    esnek_not: Some(_),
                    ..
                }),
                ..
            }
        ));

        // 3) Ders 2 Adım 6: `;` eksik + 2. satır yazılınca özel rehber gelmeli, 1. satırı silmek reddedilmeli
        app.tus(tus_bas(KeyCode::Enter)); // Kod 1'den çık -> Kod 2 (fn basla)
        satira_yaz(&mut app, "fn main() {");
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        app.tus(tus_bas(KeyCode::Enter)); // Kod 2'den çık -> Kod 3 (Adım 6: ;)
        app.tus(tus_bas(KeyCode::Down));
        satira_yaz(&mut app, "    println!(\"{} günde {} adım!\", 7, 10000);");
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        if let app::AdimDurumu::Kod {
            sonuc: Some(app::KodSonucu::Hata { neden, .. }),
            ..
        } = &app.durum
        {
            assert!(
                neden.contains("noktalı virgül"),
                "Özel noktalı virgül rehberi gelmeliydi: {neden}"
            );
        } else {
            panic!("Ders 2 Adım 6 noktalı virgül hatası vermeliydi");
        }
        // 1. satırı silerek hile yapmaya çalış -> reddedilmeli!
        app.tus(tus_bas(KeyCode::Up));
        satira_yaz(&mut app, "    ");
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        assert!(
            matches!(
                app.durum,
                app::AdimDurumu::Kod {
                    sonuc: Some(app::KodSonucu::CiktiYanlis { .. }),
                    ..
                }
            ),
            "1. satır silinerek Ders 2 Adım 6 geçilmemeli!"
        );
        // Şimdi 1. satırı `;` ile doğru yaz -> geçmeli!
        satira_yaz(&mut app, "    println!(\"Takip başlıyor\");");
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        assert!(matches!(
            app.durum,
            app::AdimDurumu::Kod {
                sonuc: Some(app::KodSonucu::Basarili { .. }),
                ..
            }
        ));

        // 4) Ders 4 Adım 3 & 6: temiz E0308 + f64 + integer -> E0277 özel rehberi
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let mut app = app::App::yeni(icerik, Some(4), None);
        while !matches!(app.durum, app::AdimDurumu::Kod { .. }) {
            app.tus(tus_bas(KeyCode::Enter));
        }
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        if let app::AdimDurumu::Kod {
            sonuc: Some(app::KodSonucu::Hata { neden, .. }),
            ..
        } = &app.durum
        {
            assert!(neden.contains("u32"), "u32 rehberi gelmeliydi: {neden}");
        } else {
            panic!("Ders 4 E0308 bekleniyordu");
        }
        satira_yaz(&mut app, "    let fiyat: u32 = 150;");
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        if let app::AdimDurumu::Kod {
            sonuc: Some(app::KodSonucu::Hata { neden, .. }),
            ..
        } = &app.durum
        {
            assert!(neden.contains("bool"), "bool rehberi gelmeliydi: {neden}");
        } else {
            panic!("Ders 4 bool E0308 bekleniyordu");
        }
        app.tus(tus_bas(KeyCode::Down));
        satira_yaz(&mut app, "    let indirimde: bool = true;");
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        assert!(matches!(
            app.durum,
            app::AdimDurumu::Kod {
                sonuc: Some(app::KodSonucu::Basarili { .. }),
                ..
            }
        ));
    }

    #[test]
    fn insan_denemesi_2_python_js_gecisli_gelistirici() {
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let genel_yok = icerik.ui("genel_neden_yok").to_string();

        // 1) Ders 3 Adım 4: ilk satırı değiştirip hile yapma reddedilmeli
        let mut app = app::App::yeni(icerik, Some(3), None);
        let mut kod_no = 0;
        while kod_no < 2 {
            if matches!(app.durum, app::AdimDurumu::Kod { .. }) {
                kod_no += 1;
                if kod_no == 2 {
                    break;
                }
            }
            if matches!(app.durum, app::AdimDurumu::Kod { .. }) {
                satira_yaz(&mut app, "    let seviye = 3;");
                app.tus(tus_bas(KeyCode::Enter));
                app.bekleyen_derlemeyi_yap();
            }
            app.tus(tus_bas(KeyCode::Enter));
        }
        satira_yaz(&mut app, "    let enerji = 90;");
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        assert!(
            matches!(
                app.durum,
                app::AdimDurumu::Kod {
                    sonuc: Some(app::KodSonucu::CiktiYanlis { .. }),
                    ..
                }
            ),
            "Başlangıç: 50 olmadan Ders 3 Adım 4 geçilmemeli!"
        );

        // 2) Ders 15 Adım 2: Python alışkanlığı `sepet.append("Süt");` -> özel push rehberi
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let mut app = app::App::yeni(icerik, Some(15), None);
        while !matches!(app.durum, app::AdimDurumu::Kod { .. }) {
            app.tus(tus_bas(KeyCode::Enter));
        }
        satira_yaz(&mut app, "    sepet.append(\"Süt\");");
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        if let app::AdimDurumu::Kod {
            sonuc: Some(app::KodSonucu::Hata { neden, cozum, .. }),
            ..
        } = &app.durum
        {
            assert_ne!(neden.trim(), genel_yok.trim());
            assert!(cozum.contains("push"), "push önerilmeliydi: {cozum}");
        } else {
            panic!("sepet.append hata vermeliydi");
        }

        // 3) Ders 18 Adım 6: `.filter(|&&n| n >= 50)` -> E0308 özel rehberi, sonra `|&n|` başarılı
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let mut app = app::App::yeni(icerik, Some(18), None);
        let mut kod_s = 0;
        loop {
            if matches!(app.durum, app::AdimDurumu::Kod { .. }) {
                kod_s += 1;
                if kod_s == 1 {
                    satira_yaz(&mut app, "        .map(|x| x * 2)");
                    app.tus(tus_bas(KeyCode::Enter));
                    app.bekleyen_derlemeyi_yap();
                    app.tus(tus_bas(KeyCode::Enter));
                    continue;
                } else if kod_s == 2 {
                    satira_yaz(&mut app, "    fiyat - indirim");
                    app.tus(tus_bas(KeyCode::Enter));
                    app.bekleyen_derlemeyi_yap();
                    app.tus(tus_bas(KeyCode::Enter));
                    continue;
                } else if kod_s == 3 {
                    break;
                }
            }
            app.tus(tus_bas(KeyCode::Enter));
        }
        satira_yaz(&mut app, "        .filter(|&&n| n >= 50)");
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        if let app::AdimDurumu::Kod {
            sonuc: Some(app::KodSonucu::Hata { neden, .. }),
            ..
        } = &app.durum
        {
            assert!(
                neden.contains("copied"),
                "copied rehberi gelmeliydi: {neden}"
            );
        } else {
            panic!("|&&n| hata vermeliydi");
        }
        satira_yaz(&mut app, "        .filter(|&n| n >= 50)");
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        assert!(matches!(
            app.durum,
            app::AdimDurumu::Kod {
                sonuc: Some(app::KodSonucu::Basarili { .. }),
                ..
            }
        ));
    }

    #[test]
    fn insan_denemesi_3_klavye_altgr_yapistirma_ve_sinir_zorlama() {
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let mut app = app::App::yeni(icerik, Some(7), None);
        // Ders 7 Adım 2: Windows Türkçe AltGr (`CONTROL | ALT`) ile `{` yazabilmeli
        while !matches!(app.durum, app::AdimDurumu::Kod { .. }) {
            app.tus(tus_bas(KeyCode::Enter));
        }
        for c in "hiz > 90 ".chars() {
            app.tus(tus_bas(KeyCode::Char(c)));
        }
        app.tus(KeyEvent::new(
            KeyCode::Char('{'),
            KeyModifiers::CONTROL | KeyModifiers::ALT,
        ));
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        assert!(matches!(
            app.durum,
            app::AdimDurumu::Kod {
                sonuc: Some(app::KodSonucu::Basarili { .. }),
                ..
            }
        ));
        app.tus(tus_bas(KeyCode::Enter));

        // Ders 7 Adım 4: `1..=14` -> `Toplam: 105` çıktısı `Toplam: 10` ile eşleşmemeli!
        while !matches!(app.durum, app::AdimDurumu::Kod { .. }) {
            app.tus(tus_bas(KeyCode::Enter));
        }
        satira_yaz(&mut app, "    for n in 1..=14 {");
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        assert!(
            matches!(
                app.durum,
                app::AdimDurumu::Kod {
                    sonuc: Some(app::KodSonucu::CiktiYanlis { .. }),
                    ..
                }
            ),
            "Toplam: 105 çıktısı Toplam: 10 olarak kabul edilmemeli!"
        );

        // Çok satırlı yapıştırma + dar/geniş/minik terminal çizimleri
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let mut app = app::App::yeni(icerik, Some(4), None);
        while !matches!(app.durum, app::AdimDurumu::Kod { .. }) {
            app.tus(tus_bas(KeyCode::Enter));
        }
        app.tus(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
        app.yapistir("let fiyat: u32 = 150;\r\n    let indirimde: bool = true;\r\n");
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        assert!(matches!(
            app.durum,
            app::AdimDurumu::Kod {
                sonuc: Some(app::KodSonucu::Basarili { .. }),
                ..
            }
        ));

        for (w, h) in [(120, 40), (80, 24), (55, 14), (30, 8)] {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            terminal.draw(|f| ui::ciz(f, &app)).unwrap();
        }
    }

    #[test]
    fn insan_denemesi_4_hata_avi_bosluk_doldurma_ve_bitirme_tuzaklari() {
        // 1) Ders 21: `Tur::Bilim => println!("Bilim"),` yazınca ceza_hesapla `;` rehberi DEĞİL `&str` rehberi gelmeli!
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let mut app = app::App::yeni(icerik, Some(21), None);
        while !matches!(app.durum, app::AdimDurumu::Kod { .. }) {
            app.tus(tus_bas(KeyCode::Enter));
        }
        satira_yaz(
            &mut app,
            "                Tur::Bilim => println!(\"Bilim\"),",
        );
        app.tus(tus_bas(KeyCode::Down));
        satira_yaz(&mut app, "    pub fn ceza_hesapla(gun: u32) -> u32 {");
        app.tus(tus_bas(KeyCode::Down));
        satira_yaz(&mut app, "        gun * GUNLUK_CEZA");
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        if let app::AdimDurumu::Kod {
            sonuc: Some(app::KodSonucu::Hata { neden, .. }),
            ..
        } = &app.durum
        {
            assert!(
                neden.contains("match self.tur"),
                "Yanlış satır rehberi çıktı: {neden}"
            );
        } else {
            panic!("println! match kolu E0308 vermeliydi");
        }

        // 2) Ders 22: Boşluk 4 (`Option::___`) doldurulmazsa ASLA geçmemeli ve `[Boşluk 4]` rehberi çıkmalı!
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let mut app = app::App::yeni(icerik, Some(22), None);
        while !matches!(app.durum, app::AdimDurumu::Kod { .. }) {
            app.tus(tus_bas(KeyCode::Enter));
        }
        satira_yaz(&mut app, "    pub const HEDEF_NEM: u32 = 50;");
        app.tus(tus_bas(KeyCode::Down));
        satira_yaz(&mut app, "    pub trait Rapor {");
        app.tus(tus_bas(KeyCode::Down));
        satira_yaz(&mut app, "        fn durum_metni(&self) -> String {");
        app.tus(tus_bas(KeyCode::Down));
        // Boşluk 4'ü bilerek atla!
        app.tus(tus_bas(KeyCode::Down));
        satira_yaz(&mut app, "        let deger: u32 = ham.parse()?;");
        app.tus(tus_bas(KeyCode::Down));
        satira_yaz(&mut app, "        .map(|s| s.nem).sum();");
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        if let app::AdimDurumu::Kod {
            sonuc: Some(app::KodSonucu::Hata { neden, .. }),
            ..
        } = &app.durum
        {
            assert!(
                neden.contains("[Boşluk 4]"),
                "Boşluk 4 özel rehberi gelmeliydi: {neden}"
            );
        } else {
            panic!("Boşluk 4 doldurulmadan derlenmemeliydi!");
        }
        // Şimdi Boşluk 4'ü `Option::None` olarak doldurup geç
        app.tus(tus_bas(KeyCode::Up));
        app.tus(tus_bas(KeyCode::Up));
        satira_yaz(&mut app, "                Option::None => \"Normal\",");
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        assert!(matches!(
            app.durum,
            app::AdimDurumu::Kod {
                sonuc: Some(app::KodSonucu::Basarili { .. }),
                ..
            }
        ));

        // 3) Ders 23: `.unwrap()` ile hile yapmak `is_err()` paniğine takılmalı ve calisma_hatasi_neden göstermeli
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let mut app = app::App::yeni(icerik, Some(23), None);
        while !matches!(app.durum, app::AdimDurumu::Kod { .. }) {
            app.tus(tus_bas(KeyCode::Enter));
        }
        let satirlar_unwrap = [
            "    pub const EK_UCRET: u32 = 25;",
            "                Durum::Yolda(il) => format!(\"{} -> Yolda ({il})\", self.kod),",
            "    pub fn sehir_bul<'a>(harita: &'a HashMap<&str, &str>, plaka: &str) -> Option<&'a str> {",
            "        let tutar: u32 = tutar_metni.parse().unwrap();",
            "    let aktif_toplam: u32 = liste.iter().filter(|s| s.aktif_mi()).map(|s| s.son_tutar()).sum();",
            "    Ok(aktif_toplam)",
        ];
        for (i, s) in satirlar_unwrap.iter().enumerate() {
            if i > 0 {
                app.tus(tus_bas(KeyCode::Down));
            }
            satira_yaz(&mut app, s);
        }
        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        assert!(
            matches!(
                app.durum,
                app::AdimDurumu::Kod {
                    sonuc: Some(app::KodSonucu::CiktiYanlis { .. }),
                    ..
                }
            ),
            "Bitirme projesinde .unwrap() reddedilmeli!"
        );
    }

    #[test]
    fn insan_denemesi_5_unutkan_arama_ve_coklu_oturum() {
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        // 1) Operatör, hata kodu ve ders başlığı aramaları
        for sorgu in [
            "SAHİPLİK",
            "*",
            "::",
            "..",
            "parse",
            "format!",
            "E0308",
            "veri tipleri",
        ] {
            let sonuclar = arama::ara(&icerik.sozluk, sorgu);
            assert!(!sonuclar.is_empty(), "'{sorgu}' araması boş dönmemeliydi!");
        }
        // "format" araması ilk sırada `parse() ve format!` dönmeli, döngüler değil
        let fmt_sonuc = arama::ara(&icerik.sozluk, "format");
        assert!(
            icerik.sozluk[fmt_sonuc[0]].ad.contains("format!"),
            "format araması yanlış terim döndü: {}",
            icerik.sozluk[fmt_sonuc[0]].ad
        );

        // 2) Arama açıkken Ctrl+F aramayı kapatmalı ('f' yazmamalı!)
        let mut app = app::App::yeni(icerik, Some(0), None);
        app.tus(tus_bas(KeyCode::Char('/')));
        assert!(app.arama.is_some());
        app.tus(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL));
        assert!(app.arama.is_none());

        // 3) Kısa Tekrar ekle -> tamamla -> geri dön -> yeni Kısa Tekrar hemen sonraya eklenmeli!
        app.tus(tus_bas(KeyCode::Char('/')));
        for c in "mut".chars() {
            app.tus(tus_bas(KeyCode::Char(c)));
        }
        app.tus(tus_bas(KeyCode::Enter));
        app.tus(tus_bas(KeyCode::Enter)); // Tekrar 1'e geç
        assert!(matches!(app.gorunum(), app::Gorunum::Tekrar { .. }));
        app.tus(tus_bas(KeyCode::Enter)); // Tekrar 1'i tamamla ve ilerle
        app.tus(tus_bas(KeyCode::Left)); // Tekrar 1'e dön
        app.tus(tus_bas(KeyCode::Left)); // Adım 0'a dön
        app.tus(tus_bas(KeyCode::Char('/')));
        for c in "E0308".chars() {
            app.tus(tus_bas(KeyCode::Char(c)));
        }
        app.tus(tus_bas(KeyCode::Enter));
        app.tus(tus_bas(KeyCode::Enter)); // Yeni eklenen E0308 hemen gelmeli!
        match app.gorunum() {
            app::Gorunum::Tekrar { ad, .. } => assert_eq!(ad, "E0308"),
            _ => panic!("Yeni eklenen E0308 Kısa Tekrarı hemen gelmeliydi!"),
        }

        // 4) Çoklu oturum JSON kaydetme / geri yükleme doğrulaması
        let json = serde_json::to_string(&app.kuyruk).unwrap();
        let geri: kuyruk::Kuyruk = serde_json::from_str(&json).unwrap();
        let icerik2 = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let app2 = app::App::yeni(icerik2, None, Some(geri));
        assert_eq!(app2.kuyruk.konum, app.kuyruk.konum);
    }

    #[test]
    fn dil_secim_ekrani_klavye_ve_farkli_boyutlarda_hatasiz_calisir() {
        // Test Yolu 1: TUI çizimi (geniş, standart, dar) + ok tuşları + rakam tuşları + Esc/Ctrl+C
        let diller = icerik::Kaynak::Gomulu.diller();
        assert!(diller.contains(&"en".to_string()));
        assert!(diller.contains(&"tr".to_string()));

        let mut secili = 0usize;
        for (w, h) in [(120, 40), (80, 24), (30, 8)] {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            terminal
                .draw(|f| dil_secici_ciz(f, &diller, secili))
                .unwrap();
        }

        // Ok tuşları + Enter
        assert!(matches!(
            dil_secim_tusu(&diller, &mut secili, tus_bas(KeyCode::Down)),
            DilSecimOlayi::Devam
        ));
        assert_eq!(secili, 1);
        assert!(matches!(
            dil_secim_tusu(&diller, &mut secili, tus_bas(KeyCode::Enter)),
            DilSecimOlayi::Secildi(ref k) if k == &diller[1]
        ));

        // Rakam tuşuyla (1 -> en, 2 -> tr) doğrudan seçim
        assert!(matches!(
            dil_secim_tusu(&diller, &mut secili, tus_bas(KeyCode::Char('1'))),
            DilSecimOlayi::Secildi(ref k) if k == &diller[0]
        ));
        assert!(matches!(
            dil_secim_tusu(&diller, &mut secili, tus_bas(KeyCode::Char('2'))),
            DilSecimOlayi::Secildi(ref k) if k == &diller[1]
        ));

        // Esc ve Ctrl+C ile temiz iptal
        assert!(matches!(
            dil_secim_tusu(&diller, &mut secili, tus_bas(KeyCode::Esc)),
            DilSecimOlayi::Iptal
        ));
        assert!(matches!(
            dil_secim_tusu(
                &diller,
                &mut secili,
                KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)
            ),
            DilSecimOlayi::Iptal
        ));
    }

    #[test]
    fn iki_dilli_en_ve_tr_ucdan_uca_gercek_rustc_ile_calisir() {
        // Test Yolu 3: Hem English hem Türkçe paketleri gerçek App + UI + rustc ile bağımsız çalışmalı
        for (dil, beklenen_baslik, kod_satiri) in [
            (
                "en",
                "Learn Rust by Doing",
                "    println!(\"Hello, Rust!\");",
            ),
            (
                "tr",
                "Rust'ı Yaparak Öğren",
                "    println!(\"Merhaba, Rust!\");",
            ),
        ] {
            let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, dil).unwrap();
            assert_eq!(icerik.ui("uygulama_adi"), beklenen_baslik);
            assert_eq!(icerik.dersler.len(), 24);

            let mut app = app::App::yeni(icerik, Some(2), None);
            while !matches!(app.durum, app::AdimDurumu::Kod { .. }) {
                app.tus(tus_bas(KeyCode::Enter));
            }
            satira_yaz(&mut app, kod_satiri);
            app.tus(tus_bas(KeyCode::Enter));
            app.bekleyen_derlemeyi_yap();
            assert!(
                matches!(
                    app.durum,
                    app::AdimDurumu::Kod {
                        sonuc: Some(app::KodSonucu::Basarili { .. }),
                        ..
                    }
                ),
                "'{dil}' dil paketinde Ders 2 Kod 1 başarılı olmalıydı!"
            );
            let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
            terminal.draw(|f| ui::ciz(f, &app)).unwrap();
        }
    }

    #[test]
    fn esnek_println_varyasyonlari_farkli_yazmissin_ama_olur_mesajiyla_kabul_edilir() {
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let mut app = app::App::yeni(icerik, Some(2), None);
        while !matches!(app.durum, app::AdimDurumu::Kod { .. }) {
            app.tus(tus_bas(KeyCode::Enter));
        }

        for varyasyon in [
            "    println!(\"merhaba dünya\");",
            "    println!(\"Merhaba Dünya\");",
            "    println!(\"merhaba rust\");",
            "    println!(\"MERHABA DÜNYA!\");",
        ] {
            satira_yaz(&mut app, varyasyon);
            app.tus(tus_bas(KeyCode::Enter));
            app.bekleyen_derlemeyi_yap();
            assert!(matches!(
                app.durum,
                app::AdimDurumu::Kod {
                    sonuc: Some(app::KodSonucu::Basarili {
                        esnek_not: Some(_),
                        ..
                    }),
                    ..
                }
            ));
        }
    }

    #[test]
    fn sirali_hata_avi_5_hatayi_gercekten_tek_tek_gosterir() {
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let mut app = app::App::yeni(icerik, Some(21), None);
        while !matches!(app.durum, app::AdimDurumu::Kod { .. }) {
            app.tus(tus_bas(KeyCode::Enter));
        }

        app.tus(tus_bas(KeyCode::Enter));
        app.bekleyen_derlemeyi_yap();
        if let app::AdimDurumu::Kod {
            sonuc: Some(app::KodSonucu::Hata { ham, neden, .. }),
            ..
        } = &app.durum
        {
            let error_sayisi = ham.lines().filter(|l| l.starts_with("error")).count();
            assert_eq!(error_sayisi, 1);
            assert!(neden.contains("Sıralı Hata Avı"));
        } else {
            panic!("Hata Avı başlangıçta hata göstermeliydi");
        }
    }

    #[test]
    fn bitirme_projesi_15_farkli_olasi_kod_varyasyonunu_kabul_eder() {
        let icerik = icerik::yukle(&icerik::Kaynak::Gomulu, "tr").unwrap();
        let icerik::Adim::Kod {
            kod,
            beklenen_cikti,
            ..
        } = &icerik.dersler[23].adimlar[1]
        else {
            panic!("Ders 23 Adım 1 Kod olmalı");
        };
        let beklenen = beklenen_cikti.as_deref().unwrap();

        let varyasyonlar: &[[&str; 6]] = &[
            [
                "    pub const EK_UCRET: u32 = 25;",
                "                Durum::Yolda(il) => format!(\"{} -> Yolda ({il})\", self.kod),",
                "    pub fn sehir_bul<'a>(harita: &'a HashMap<&str, &str>, plaka: &str) -> Option<&'a str> {",
                "        let tutar: u32 = tutar_metni.parse()?;",
                "    let aktif_toplam: u32 = liste.iter().filter(|s| s.aktif_mi()).map(|s| s.son_tutar()).sum();",
                "    Ok(aktif_toplam)",
            ],
            [
                "    const EK_UCRET: u32 = 25;",
                "                Durum::Yolda(sehir) => format!(\"{}: {}\", self.kod, sehir),",
                "    pub fn sehir_bul<'a>(harita: &'a HashMap<&str, &str>, plaka: &str) -> Option<&'a str> {",
                "        let tutar: u32 = tutar_metni.parse()?;",
                "    let aktif_toplam: u32 = liste.iter().filter(|s| s.aktif_mi()).map(|s| s.son_tutar()).sum();",
                "    return Ok(aktif_toplam);",
            ],
            [
                "    pub const EK_UCRET: u32 = 25;",
                "                Durum::Yolda(s) => String::from(s),",
                "    pub fn sehir_bul<'a>(harita: &HashMap<&str, &'a str>, plaka: &str) -> Option<&'a str> {",
                "        let tutar: u32 = tutar_metni.parse::<u32>()?;",
                "    let aktif_toplam: u32 = liste.iter().filter(|s| s.aktif_mi()).map(Siparis::son_tutar).sum();",
                "    Ok(aktif_toplam)",
            ],
            [
                "    const EK_UCRET: u32 = 25;",
                "                Durum::Yolda(_) => \"Yolda\".to_string(),",
                "    pub fn sehir_bul<'k>(harita: &'k HashMap<&str, &str>, plaka: &str) -> Option<&'k str> {",
                "        let tutar: u32 = tutar_metni.trim().parse()?;",
                "    let aktif_toplam: u32 = liste.iter().filter(|s| s.aktif_mi()).map(|s| s.son_tutar()).sum();",
                "    Ok(aktif_toplam)",
            ],
            [
                "    pub const EK_UCRET: u32 = 25;",
                "                _ => format!(\"Kargoda: {}\", self.kod),",
                "    pub fn sehir_bul<'a, 'b>(harita: &'a HashMap<&'b str, &'a str>, plaka: &str) -> Option<&'a str> {",
                "        let tutar: u32 = tutar_metni.parse()?;",
                "    let aktif_toplam: u32 = liste.iter().filter_map(|s| if s.aktif_mi() { Some(s.son_tutar()) } else { None }).sum();",
                "    Ok(aktif_toplam)",
            ],
            [
                "    const EK_UCRET: u32 = 25;",
                "                Durum::Yolda(il) => self.kod.clone() + \" \" + il,",
                "    pub fn sehir_bul<'a>(harita: &'a HashMap<&str, &str>, plaka: &str) -> Option<&'a str> {",
                "        let tutar: u32 = u32::from_str_radix(tutar_metni, 10)?;",
                "    let aktif_toplam: u32 = liste.iter().filter_map(|s| s.aktif_mi().then(|| s.son_tutar())).sum();",
                "    Ok(aktif_toplam)",
            ],
            [
                "    pub const EK_UCRET: u32 = 25;",
                "                Durum::Yolda(il) => format!(\"{il}\"),",
                "    pub fn sehir_bul<'a>(harita: &'a HashMap<&str, &str>, plaka: &str) -> Option<&'a str> {",
                "        let tutar: u32 = tutar_metni.parse()?;",
                "    let aktif_toplam: u32 = liste.iter().map(|s| if s.aktif_mi() { s.son_tutar() } else { 0 }).sum();",
                "    Ok(aktif_toplam)",
            ],
            [
                "    pub const EK_UCRET: u32 = 25;",
                "                Durum::Yolda(il) => format!(\"{il}\"),",
                "    pub fn sehir_bul<'a>(harita: &'a HashMap<&str, &str>, plaka: &str) -> Option<&'a str> {",
                "        let tutar: u32 = tutar_metni.parse()?;",
                "    let aktif_toplam: u32 = liste.iter().fold(0, |top, s| if s.aktif_mi() { top + s.son_tutar() } else { top });",
                "    Ok(aktif_toplam)",
            ],
            [
                "    pub const EK_UCRET: u32 = 25;",
                "                Durum::Yolda(il) => format!(\"{il}\"),",
                "    pub fn sehir_bul<'a>(harita: &'a HashMap<&str, &str>, plaka: &str) -> Option<&'a str> {",
                "        let tutar: u32 = tutar_metni.parse()?;",
                "    let aktif_toplam: u32 = liste.into_iter().filter(|s| s.aktif_mi()).map(|s| s.son_tutar()).sum();",
                "    Ok(aktif_toplam)",
            ],
            [
                "    pub const EK_UCRET: u32 = 25;",
                "                Durum::Yolda(il) => format!(\"{il}\"),",
                "    pub fn sehir_bul<'a>(harita: &'a HashMap<&str, &str>, plaka: &str) -> Option<&'a str> {",
                "        let tutar: u32 = tutar_metni.parse()?;",
                "    let aktif_toplam: u32 = { let mut t = 0; for s in &liste { if s.aktif_mi() { t += s.son_tutar(); } } t };",
                "    Ok(aktif_toplam)",
            ],
            [
                "    pub const EK_UCRET: u32 = 25;",
                "                Durum::Yolda(il) => format!(\"{il}\"),",
                "    pub fn sehir_bul<'a>(harita: &'a HashMap<&str, &str>, plaka: &str) -> Option<&'a str> {",
                "        let tutar: u32 = tutar_metni.parse()?;",
                "    let aktif_toplam: u32 = liste.iter().filter(|s| !matches!(s.durum, Durum::Iptal)).map(|s| s.tutar + lojistik::EK_UCRET).sum();",
                "    Ok(aktif_toplam)",
            ],
            [
                "    pub const EK_UCRET: u32 = 25;",
                "                Durum::Yolda(il) => format!(\"{il}\"),",
                "    pub fn sehir_bul<'a>(harita: &'a HashMap<&str, &str>, plaka: &str) -> Option<&'a str> {",
                "        let tutar: u32 = match tutar_metni.parse() { Ok(v) => v, Err(e) => return Err(e) };",
                "    let aktif_toplam: u32 = liste.iter().filter(|s| s.aktif_mi()).map(|s| s.son_tutar()).sum();",
                "    Result::Ok(aktif_toplam)",
            ],
            [
                "    pub static EK_UCRET: u32 = 25;",
                "                Durum::Yolda(il) => format!(\"{il}\"),",
                "    pub fn sehir_bul<'a>(harita: &'a HashMap<&str, &str>, plaka: &str) -> Option<&'a str> {",
                "        let tutar: u32 = tutar_metni.parse()?;",
                "    let aktif_toplam: u32 = liste.iter().filter(|s| match s.durum { Durum::Iptal => false, _ => true }).map(|s| s.son_tutar()).sum();",
                "    Ok(aktif_toplam)",
            ],
            [
                "    const EK_UCRET: u32 = 25;",
                "                Durum::Yolda(il) => il.clone(),",
                "    pub fn sehir_bul<'depo>(harita: &'depo HashMap<&str, &str>, plaka: &str) -> Option<&'depo str> {",
                "        let tutar = tutar_metni.parse::<u32>()?;",
                "    let aktif_toplam = liste.iter().filter(|x| x.aktif_mi()).map(|x| x.son_tutar()).sum::<u32>();",
                "    Ok(aktif_toplam)",
            ],
            [
                "    pub const EK_UCRET: u32 = 25;",
                "                Durum::Yolda(il) => format!(\"{} ({il})\", self.kod),",
                "    pub fn sehir_bul<'a>(harita: &'a HashMap<&'a str, &'a str>, plaka: &str) -> Option<&'a str> {",
                "        let tutar: u32 = str::parse::<u32>(tutar_metni)?;",
                "    let aktif_toplam: u32 = { let mut i = 0; let mut t = 0; while i < liste.len() { if liste[i].aktif_mi() { t += liste[i].son_tutar(); } i += 1; } t };",
                "    Ok(aktif_toplam)",
            ],
        ];

        for (vi, v) in varyasyonlar.iter().enumerate() {
            let mut satirlar = app::kodu_ayristir(kod);
            let mut k = 0;
            for s in &mut satirlar {
                if s.duzenlenebilir {
                    s.metin = v[k].chars().collect();
                    k += 1;
                }
            }
            let kaynak = satirlar
                .iter()
                .map(|s| s.metin.iter().collect::<String>())
                .collect::<Vec<_>>()
                .join("\n")
                + "\n";
            match derleyici::derle_ve_calistir(&kaynak) {
                derleyici::Sonuc::Calisti { cikti, .. } => {
                    assert!(
                        cikti.contains(beklenen),
                        "Bitirme Projesi Varyasyon #{} çıktı uyuşmadı: {cikti}",
                        vi + 1
                    );
                }
                diger => panic!(
                    "Bitirme Projesi Varyasyon #{} derlenemedi: {diger:?}",
                    vi + 1
                ),
            }
        }
    }
}
