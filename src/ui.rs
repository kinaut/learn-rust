//! Terminal arayüzü (ratatui). Sadece çizer; hiçbir durumu değiştirmez.
//! Açık ve koyu (light/dark) tüm terminal temalarıyla uyumlu olması için düz metinlerde
//! sabit `Color::White` yerine terminalin doğal ön plan rengi (`Color::Reset`) kullanılır.

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::app::{AdimDurumu, App, Gorunum, KodSonucu, KomutSonucu};
use crate::icerik::Adim;
use crate::kuyruk::Tur;

const VURGU: Color = Color::Rgb(247, 76, 0); // Rust turuncusu
const KOD: Color = Color::Rgb(215, 153, 33); // Hem açık hem koyu temada okunaklı kehribar/altın
const SOLUK: Color = Color::DarkGray;
const BASARI: Color = Color::Green;
const HATA: Color = Color::Rgb(220, 60, 60);
const BILGI: Color = Color::Cyan;
const METIN: Color = Color::Reset;

fn kutu(baslik: &str, renk: Color) -> Block<'_> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(renk))
        .title(Span::styled(
            format!(" {baslik} "),
            Style::default().fg(renk).add_modifier(Modifier::BOLD),
        ))
}

/// `ters tırnak` içindeki parçaları kod rengiyle boyar.
fn bicimle(metin: &str, temel: Style) -> Vec<Line<'static>> {
    metin
        .trim_matches('\n')
        .lines()
        .map(|satir| {
            let mut spanlar = Vec::new();
            for (i, parca) in satir.split('`').enumerate() {
                if parca.is_empty() {
                    continue;
                }
                let stil = if i % 2 == 1 {
                    Style::default().fg(KOD).add_modifier(Modifier::BOLD)
                } else {
                    temel
                };
                spanlar.push(Span::styled(parca.to_string(), stil));
            }
            Line::from(spanlar)
        })
        .collect()
}

/// Metnin verilen genişlikte kelime sarması (`Wrap`) sonrası gerçek satır sayısını hesaplar.
fn yukseklik(satirlar: &[Line<'static>], genislik: u16) -> u16 {
    let g = genislik.max(1) as usize;
    let mut toplam = 0usize;
    for satir in satirlar {
        let metin: String = satir.spans.iter().map(|s| s.content.as_ref()).collect();
        if metin.is_empty() {
            toplam += 1;
            continue;
        }
        let mut satir_gen = 0usize;
        let mut satir_say = 1usize;
        for parca in metin.split_inclusive(' ') {
            let pw = parca.width();
            if satir_gen > 0 && satir_gen + pw > g {
                satir_say += 1;
                satir_gen = 0;
            }
            if pw > g {
                let kalan = pw.saturating_sub(g.saturating_sub(satir_gen));
                satir_say += kalan.div_ceil(g);
                satir_gen = kalan % g;
            } else {
                satir_gen += pw;
            }
        }
        toplam += satir_say;
    }
    toplam.min(u16::MAX as usize) as u16
}

/// Bir paragrafın kendi içeriğinden daha fazla kaydırılıp boşluğa düşmesini engeller ve
/// `app.son_maks_kaydirma` tavanını günceller (overscroll / ölü tuş koruması).
fn kaydirma_sinirla(app: &App, satirlar: &[Line<'static>], kutu_alani: Rect) -> u16 {
    let ic_genislik = kutu_alani.width.saturating_sub(2).max(1);
    let ic_yukseklik = kutu_alani.height.saturating_sub(2);
    let toplam = yukseklik(satirlar, ic_genislik);
    let maks = toplam.saturating_sub(ic_yukseklik);
    app.son_maks_kaydirma
        .set(app.son_maks_kaydirma.get().max(maks));
    app.kaydirma.min(maks)
}

/// Uzun tek satırlık girdileri (96+ karakterlik kod, komut veya arama) yatay olarak kaydırır;
/// `(gorunen_dilim, imlecin_gorunen_x_ofseti)` döndürür.
pub fn yatay_dilimle(metin: &[char], imlec: usize, maks_genislik: usize) -> (String, u16) {
    if maks_genislik == 0 {
        return (String::new(), 0);
    }
    let imlec = imlec.min(metin.len());
    let imlec_sutun: usize = metin[..imlec].iter().map(|c| c.width().unwrap_or(0)).sum();
    let aktif_kar_gen = metin.get(imlec).and_then(|c| c.width()).unwrap_or(1).max(1);
    let gereken_sag = imlec_sutun + aktif_kar_gen.min(maks_genislik);
    let baslangic_sutun = gereken_sag.saturating_sub(maks_genislik);

    let mut gorunen = String::new();
    let mut suanki_sutun = 0usize;
    let mut gercek_baslangic = None;
    let mut eklenen_genislik = 0usize;

    for &c in metin {
        let w = c.width().unwrap_or(0);
        if suanki_sutun < baslangic_sutun || (w == 0 && gercek_baslangic.is_none()) {
            suanki_sutun += w;
            continue;
        }
        if gercek_baslangic.is_none() {
            gercek_baslangic = Some(suanki_sutun);
        }
        if eklenen_genislik + w > maks_genislik {
            break;
        }
        gorunen.push(c);
        eklenen_genislik += w;
        suanki_sutun += w;
    }

    let bas = gercek_baslangic.unwrap_or(imlec_sutun);
    let imlec_x = imlec_sutun
        .saturating_sub(bas)
        .min(maks_genislik.saturating_sub(1)) as u16;
    (gorunen, imlec_x)
}

pub fn ciz(f: &mut Frame, app: &App) {
    app.son_maks_kaydirma.set(0);
    let ekran = f.area();
    if ekran.width < 48 || ekran.height < 12 {
        f.render_widget(
            Paragraph::new(app.icerik.ui("kucuk_ekran_uyari")).wrap(Wrap { trim: true }),
            ekran,
        );
        return;
    }

    let ana = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(5),
            Constraint::Length(2),
        ])
        .split(ekran);

    ust_cubuk(f, app, ana[0]);

    let sol_genislik = if ekran.width >= 115 { 40 } else { 30 };
    let orta = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(sol_genislik), Constraint::Min(30)])
        .split(ana[1]);
    yol_haritasi(f, app, orta[0]);
    icerik_alani(f, app, orta[1]);
    alt_cubuk(f, app, ana[2]);

    if app.arama.is_some() {
        arama_sonuclari(f, app, ana[0], ana[1]);
    }
}

fn ust_cubuk(f: &mut Frame, app: &App, alan: Rect) {
    let arama_genislik = if alan.width >= 100 { 44 } else { 28 };
    let parcalar = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(20), Constraint::Length(arama_genislik)])
        .split(alan);

    let ders = &app.icerik.dersler[app.kuyruk.simdiki_ders()];
    let tamam = app.kuyruk.tamamlanan_sayisi();
    let toplam = app.kuyruk.ogeler.len().max(1);
    let yuzde = (tamam * 100) / toplam;
    let ilerleme = app
        .icerik
        .ui("ilerleme_etiketi")
        .replace("{tamam}", &tamam.to_string())
        .replace("{toplam}", &toplam.to_string())
        .replace("{yuzde}", &yuzde.to_string());

    let baslik = Line::from(vec![
        Span::styled(" 🦀 ", Style::default()),
        Span::styled(
            app.icerik.ui("uygulama_adi"),
            Style::default().fg(VURGU).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │ ", Style::default().fg(SOLUK)),
        Span::styled(ders.baslik.clone(), Style::default().fg(METIN)),
        Span::styled(format!("  [{ilerleme}]"), Style::default().fg(SOLUK)),
    ]);
    f.render_widget(Paragraph::new(baslik).block(kutu("", SOLUK)), parcalar[0]);

    // Sağ üst arama çubuğu
    let acik = app.arama.is_some();
    let renk = if acik { VURGU } else { SOLUK };
    let ic_genislik = parcalar[1].width.saturating_sub(3) as usize;
    let (ic, imlec_ofset) = match &app.arama {
        Some(a) if !a.metin.is_empty() => {
            let (gorunen, x) = yatay_dilimle(&a.metin, a.imlec, ic_genislik);
            (
                Line::from(Span::styled(gorunen, Style::default().fg(METIN))),
                x,
            )
        }
        _ => (
            Line::from(Span::styled(
                app.icerik.ui("arama_ipucu"),
                Style::default().fg(SOLUK),
            )),
            0,
        ),
    };
    let ipucu = if acik {
        ""
    } else if app.yazi_modunda() {
        " (Ctrl+F)"
    } else {
        " (/)"
    };
    let baslik = format!("🔍 {}{ipucu}", app.icerik.ui("arama_baslik"));
    f.render_widget(Paragraph::new(ic).block(kutu(&baslik, renk)), parcalar[1]);
    if app.arama.is_some() && parcalar[1].width > 2 && parcalar[1].height > 1 {
        let x = parcalar[1].x + 1 + imlec_ofset;
        f.set_cursor_position(Position::new(
            x.min(parcalar[1].right().saturating_sub(2)),
            parcalar[1].y + 1,
        ));
    }
}

fn arama_sonuclari(f: &mut Frame, app: &App, ust: Rect, orta: Rect) {
    let Some(a) = &app.arama else { return };
    let genislik = 60.min(orta.width);
    let mut satirlar: Vec<Line<'static>> = Vec::new();
    let mut odak_satir: u16 = 0;

    if a.metin.is_empty() {
        satirlar.push(Line::from(Span::styled(
            app.icerik.ui("arama_ipucu").to_string(),
            Style::default().fg(SOLUK),
        )));
    } else if a.sonuclar.is_empty() {
        satirlar.push(Line::from(Span::styled(
            app.icerik.ui("arama_sonuc_yok").to_string(),
            Style::default().fg(SOLUK),
        )));
    }
    for (i, &t) in a.sonuclar.iter().enumerate() {
        let terim = &app.icerik.sozluk[t];
        let secili = i == a.secili;
        if secili {
            odak_satir = satirlar.len() as u16;
        }
        let isaret = if secili { "▸ " } else { "  " };
        let stil = if secili {
            Style::default()
                .fg(VURGU)
                .add_modifier(Modifier::BOLD | Modifier::REVERSED)
        } else {
            Style::default().fg(METIN)
        };
        satirlar.push(Line::from(Span::styled(
            format!("{isaret}{}", terim.ad),
            stil,
        )));
        if secili {
            let ilk = terim.ozet.trim().lines().next().unwrap_or("");
            satirlar.push(Line::from(Span::styled(
                format!("   {ilk}"),
                Style::default().fg(SOLUK),
            )));
        }
    }
    let ic_gen = genislik.saturating_sub(2).max(1);
    let toplam_y = yukseklik(&satirlar, ic_gen);
    let yuk = (toplam_y + 2).min(orta.height);
    let ic_yuk = yuk.saturating_sub(2);
    let maks_kaydir = toplam_y.saturating_sub(ic_yuk);
    let kaydir = if ic_yuk > 0 && odak_satir >= ic_yuk {
        odak_satir.saturating_sub(ic_yuk / 2).min(maks_kaydir)
    } else {
        0
    };

    let alan = Rect {
        x: ust.right().saturating_sub(genislik),
        y: ust.bottom(),
        width: genislik,
        height: yuk,
    };
    f.render_widget(Clear, alan);
    f.render_widget(
        Paragraph::new(satirlar)
            .wrap(Wrap { trim: false })
            .scroll((kaydir, 0))
            .block(kutu(app.icerik.ui("arama_baslik"), VURGU)),
        alan,
    );
}

fn yol_haritasi(f: &mut Frame, app: &App, alan: Rect) {
    let simdiki_ders = app.kuyruk.simdiki_ders();
    let secici_aktif = app.ders_secici;
    let mut satirlar: Vec<Line> = Vec::new();
    let mut odak_satir_no: u16 = 0;

    for (di, ders) in app.icerik.dersler.iter().enumerate() {
        let dugumler: Vec<(usize, &crate::kuyruk::Dugum)> = app
            .kuyruk
            .ogeler
            .iter()
            .enumerate()
            .filter(|(_, d)| match d.tur {
                Tur::Adim { ders, .. } | Tur::Tekrar { ders, .. } => ders == di,
            })
            .collect();
        // Dersin yeşil tik (`✓`) durumu yalnızca gerçek ders adımlarına (`Tur::Adim`) göre hesaplanır
        let hepsi_tamam = dugumler
            .iter()
            .filter(|(_, d)| matches!(d.tur, Tur::Adim { .. }))
            .all(|(_, d)| d.tamam);
        let secici_burada = secici_aktif == Some(di);
        if secici_burada {
            odak_satir_no = satirlar.len() as u16;
        }

        let (isaret, renk) = if di == simdiki_ders {
            ("▶", VURGU)
        } else if hepsi_tamam {
            ("✓", BASARI)
        } else if ders.ara_ders {
            ("🧩", BILGI)
        } else {
            ("·", SOLUK)
        };
        let baslik_metni = if ders.ara_ders && di == simdiki_ders {
            format!("🧩 {}", ders.baslik)
        } else {
            ders.baslik.clone()
        };
        let ders_stili = if secici_burada {
            Style::default()
                .fg(VURGU)
                .add_modifier(Modifier::BOLD | Modifier::REVERSED)
        } else if di == simdiki_ders {
            Style::default().fg(METIN).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(renk)
        };
        satirlar.push(Line::from(vec![
            Span::styled(format!("{isaret} {di}. "), Style::default().fg(renk)),
            Span::styled(baslik_metni, ders_stili),
        ]));

        if di != simdiki_ders || secici_aktif.is_some() {
            continue;
        }
        for (i, d) in dugumler {
            let burada = i == app.kuyruk.konum;
            if burada {
                odak_satir_no = satirlar.len() as u16;
            }
            let (ad, tekrar) = match d.tur {
                Tur::Adim { ders, adim } => (
                    app.icerik.dersler[ders].adimlar[adim].baslik().to_string(),
                    false,
                ),
                Tur::Tekrar { terim, .. } => (
                    format!(
                        "{}: {}",
                        app.icerik.ui("kisa_tekrar"),
                        app.icerik.sozluk[terim].ad
                    ),
                    true,
                ),
            };
            let isaret = if burada {
                "▸"
            } else if tekrar {
                "↺"
            } else if d.tamam {
                "✓"
            } else {
                " "
            };
            let renk = if burada {
                KOD
            } else if tekrar {
                BILGI
            } else if d.tamam {
                BASARI
            } else {
                SOLUK
            };
            satirlar.push(Line::from(Span::styled(
                format!("   {isaret} {ad}"),
                Style::default().fg(renk),
            )));
        }
    }

    let ic_yukseklik = alan.height.saturating_sub(2);
    let maks_kaydir = (satirlar.len() as u16).saturating_sub(ic_yukseklik);
    let kaydir = if ic_yukseklik > 0 && odak_satir_no >= ic_yukseklik {
        odak_satir_no
            .saturating_sub(ic_yukseklik / 2)
            .min(maks_kaydir)
    } else {
        0
    };

    let (kutu_baslik, kutu_renk) = if secici_aktif.is_some() {
        (app.icerik.ui("ders_sec_baslik"), VURGU)
    } else {
        (app.icerik.ui("yol_haritasi"), SOLUK)
    };

    f.render_widget(
        Paragraph::new(satirlar)
            .scroll((kaydir, 0))
            .block(kutu(kutu_baslik, kutu_renk)),
        alan,
    );
}

fn alt_cubuk(f: &mut Frame, app: &App, alan: Rect) {
    let tuslar = if app.arama.is_some() {
        "tus_arama"
    } else if app.ders_secici.is_some() {
        "tus_ders_sec"
    } else {
        match &app.durum {
            AdimDurumu::Okuma => "tus_anlatim",
            AdimDurumu::Secim {
                geri_bildirim: Some((true, _)),
                ..
            } => "tus_bitti",
            AdimDurumu::Secim { .. } => "tus_secim",
            AdimDurumu::Komut {
                sonuc: Some(KomutSonucu::Basarili { .. }),
                ..
            } => "tus_bitti",
            AdimDurumu::Komut { .. } => "tus_komut",
            AdimDurumu::Kod {
                sonuc: Some(KodSonucu::Basarili { .. }),
                ..
            } => "tus_bitti",
            AdimDurumu::Kod { .. } => "tus_kod",
        }
    };
    let bildirim = app.bildirim.clone().unwrap_or_default();
    let metin = vec![
        Line::from(Span::styled(
            format!(" {bildirim}"),
            Style::default().fg(BILGI).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            format!(" {}", app.icerik.ui(tuslar)),
            Style::default().fg(SOLUK),
        )),
    ];
    f.render_widget(Paragraph::new(metin), alan);
}

// ---------------------------------------------------------------------------
// Sağdaki ana içerik alanı
// ---------------------------------------------------------------------------

fn icerik_alani(f: &mut Frame, app: &App, alan: Rect) {
    match app.gorunum() {
        Gorunum::Tekrar { ad, ozet, ders } => {
            let mut s = bicimle(ozet, Style::default().fg(METIN));
            if let Some(d) = ders {
                s.push(Line::default());
                s.push(Line::from(Span::styled(
                    app.icerik.ui("ilgili_ders").replace("{ders}", d),
                    Style::default().fg(SOLUK),
                )));
            }
            let baslik = format!("↺ {}: {ad}", app.icerik.ui("kisa_tekrar"));
            let kaydir = kaydirma_sinirla(app, &s, alan);
            f.render_widget(
                Paragraph::new(s)
                    .wrap(Wrap { trim: false })
                    .scroll((kaydir, 0))
                    .block(kutu(&baslik, BILGI)),
                alan,
            );
        }
        Gorunum::Adim(Adim::Anlatim { baslik, metin }) => {
            let s = bicimle(metin, Style::default().fg(METIN));
            let kaydir = kaydirma_sinirla(app, &s, alan);
            f.render_widget(
                Paragraph::new(s)
                    .wrap(Wrap { trim: false })
                    .scroll((kaydir, 0))
                    .block(kutu(baslik, VURGU)),
                alan,
            );
        }
        Gorunum::Adim(Adim::Secim {
            baslik,
            soru,
            secenekler,
            ..
        }) => secim_ciz(f, app, alan, baslik, soru, secenekler),
        Gorunum::Adim(Adim::Komut {
            baslik,
            gorev,
            basari,
            yanlis_neden,
            yanlis_cozum,
            ..
        }) => komut_ciz(
            f,
            app,
            alan,
            baslik,
            gorev,
            basari,
            yanlis_neden,
            yanlis_cozum,
        ),
        Gorunum::Adim(Adim::Kod {
            baslik,
            gorev,
            basari,
            ..
        }) => kod_ciz(f, app, alan, baslik, gorev, basari),
    }
}

fn secim_ciz(
    f: &mut Frame,
    app: &App,
    alan: Rect,
    baslik: &str,
    soru: &str,
    secenekler: &[String],
) {
    let AdimDurumu::Secim {
        secili,
        geri_bildirim,
    } = &app.durum
    else {
        return;
    };
    let mut s = bicimle(
        soru,
        Style::default().fg(METIN).add_modifier(Modifier::BOLD),
    );
    s.push(Line::default());
    for (i, sec) in secenekler.iter().enumerate() {
        let aktif = i == *secili;
        let stil = if aktif {
            Style::default().fg(KOD).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(METIN)
        };
        let mut satir = vec![Span::styled(
            format!("  {} {}) ", if aktif { "▸" } else { " " }, i + 1),
            stil,
        )];
        for l in bicimle(sec, stil) {
            satir.extend(l.spans);
        }
        s.push(Line::from(satir));
    }
    if let Some((dogru, metin)) = geri_bildirim {
        s.push(Line::default());
        let (yanit_baslik, renk) = if *dogru {
            (app.icerik.ui("dogru_cevap"), BASARI)
        } else {
            (app.icerik.ui("yanlis_cevap"), HATA)
        };
        s.push(Line::from(Span::styled(
            yanit_baslik.to_string(),
            Style::default().fg(renk).add_modifier(Modifier::BOLD),
        )));
        s.extend(bicimle(metin, Style::default().fg(METIN)));
        if *dogru {
            s.push(Line::default());
            s.push(Line::from(Span::styled(
                app.icerik.ui("devam_et").to_string(),
                Style::default().fg(SOLUK),
            )));
        }
    }
    let kaydir = kaydirma_sinirla(app, &s, alan);
    f.render_widget(
        Paragraph::new(s)
            .wrap(Wrap { trim: false })
            .scroll((kaydir, 0))
            .block(kutu(baslik, VURGU)),
        alan,
    );
}

#[allow(clippy::too_many_arguments)]
fn komut_ciz(
    f: &mut Frame,
    app: &App,
    alan: Rect,
    baslik: &str,
    gorev: &str,
    basari: &str,
    yanlis_neden: &str,
    yanlis_cozum: &str,
) {
    let AdimDurumu::Komut {
        girdi,
        imlec,
        sonuc,
        cozum_acik,
    } = &app.durum
    else {
        return;
    };
    let gorev_s = bicimle(gorev, Style::default().fg(METIN));
    let gorev_y = (yukseklik(&gorev_s, alan.width.saturating_sub(2)) + 2).min(alan.height / 2);
    let parcalar = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(gorev_y),
            Constraint::Length(3),
            Constraint::Min(3),
        ])
        .split(alan);

    f.render_widget(
        Paragraph::new(gorev_s)
            .wrap(Wrap { trim: false })
            .block(kutu(
                &format!("{} — {baslik}", app.icerik.ui("gorev")),
                VURGU,
            )),
        parcalar[0],
    );

    let istem = app.icerik.ui("komut_istem");
    let kullanilabilir = parcalar[1].width.saturating_sub(3 + istem.width() as u16) as usize;
    let (gorunen_yazi, imlec_ofset) = yatay_dilimle(girdi, *imlec, kullanilabilir);
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(istem.to_string(), Style::default().fg(BILGI)),
            Span::styled(gorunen_yazi, Style::default().fg(METIN)),
        ]))
        .block(kutu(app.icerik.ui("terminal_baslik"), SOLUK)),
        parcalar[1],
    );
    if app.arama.is_none()
        && app.ders_secici.is_none()
        && parcalar[1].width > 2
        && parcalar[1].height > 1
    {
        f.set_cursor_position(Position::new(
            (parcalar[1].x + 1 + istem.width() as u16 + imlec_ofset)
                .min(parcalar[1].right().saturating_sub(2)),
            parcalar[1].y + 1,
        ));
    }

    let mut s: Vec<Line<'static>> = Vec::new();
    let mut renk = SOLUK;
    match sonuc {
        Some(KomutSonucu::Basarili { cikti }) => {
            renk = BASARI;
            s.push(Line::from(Span::styled(
                app.icerik.ui("komut_calisti").to_string(),
                Style::default().fg(BASARI),
            )));
            s.push(Line::default());
            for l in cikti.lines() {
                s.push(Line::from(Span::styled(
                    format!("  {l}"),
                    Style::default().fg(KOD),
                )));
            }
            s.push(Line::default());
            s.extend(bicimle(basari, Style::default().fg(METIN)));
            s.push(Line::default());
            s.push(Line::from(Span::styled(
                app.icerik.ui("devam_et").to_string(),
                Style::default().fg(SOLUK),
            )));
        }
        Some(KomutSonucu::Yanlis) => {
            renk = if *cozum_acik { BILGI } else { HATA };
            rehber_satirlari_olustur(&mut s, app, *cozum_acik, yanlis_neden, yanlis_cozum);
        }
        Some(KomutSonucu::Sistem(e)) => {
            renk = HATA;
            s.push(Line::from(Span::styled(
                e.clone(),
                Style::default().fg(HATA),
            )));
        }
        None => {}
    }
    let kaydir = kaydirma_sinirla(app, &s, parcalar[2]);
    f.render_widget(
        Paragraph::new(s)
            .wrap(Wrap { trim: false })
            .scroll((kaydir, 0))
            .block(kutu(app.icerik.ui("cikti"), renk)),
        parcalar[2],
    );
}

fn rehber_satirlari_olustur(
    s: &mut Vec<Line<'static>>,
    app: &App,
    cozum_acik: bool,
    neden: &str,
    cozum: &str,
) {
    let normal = Style::default().fg(METIN);
    if cozum_acik {
        s.push(Line::from(Span::styled(
            format!("💡 {}", app.icerik.ui("cozum_baslik")),
            Style::default().fg(BILGI).add_modifier(Modifier::BOLD),
        )));
        s.extend(bicimle(cozum, normal));
        s.push(Line::default());
        s.push(Line::from(Span::styled(
            format!("🔍 {}", app.icerik.ui("neden_baslik")),
            Style::default().fg(KOD).add_modifier(Modifier::BOLD),
        )));
        s.extend(bicimle(neden, normal));
    } else {
        s.push(Line::from(Span::styled(
            format!("🔍 {}", app.icerik.ui("neden_baslik")),
            Style::default().fg(KOD).add_modifier(Modifier::BOLD),
        )));
        s.extend(bicimle(neden, normal));
        s.push(Line::default());
        s.push(Line::from(Span::styled(
            format!("💡 {}", app.icerik.ui("cozum_gizli")),
            Style::default().fg(BILGI).add_modifier(Modifier::BOLD),
        )));
    }
}

fn kod_ciz(f: &mut Frame, app: &App, alan: Rect, baslik: &str, gorev: &str, basari: &str) {
    let AdimDurumu::Kod {
        satirlar,
        aktif_satir,
        imlec,
        kod_kaydir_farki,
        sonuc,
        cozum_acik,
    } = &app.durum
    else {
        return;
    };

    let gorev_s = bicimle(gorev, Style::default().fg(METIN));
    let gorev_tavan_yuzde = if sonuc.is_none() { 42 } else { 30 };
    let gorev_y = (yukseklik(&gorev_s, alan.width.saturating_sub(2)) + 2)
        .min(alan.height * gorev_tavan_yuzde / 100)
        .max(4);
    let min_cikti_y: u16 = if sonuc.is_none() { 3 } else { 9 };
    let maks_kod_y = alan.height.saturating_sub(gorev_y + min_cikti_y).max(4);
    let kod_y = (satirlar.len() as u16 + 2).min(maks_kod_y).max(4);
    let parcalar = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(gorev_y),
            Constraint::Length(kod_y),
            Constraint::Min(3),
        ])
        .split(alan);

    let gorev_kaydir = if sonuc.is_none() {
        kaydirma_sinirla(app, &gorev_s, parcalar[0])
    } else {
        0
    };
    f.render_widget(
        Paragraph::new(gorev_s)
            .wrap(Wrap { trim: false })
            .scroll((gorev_kaydir, 0))
            .block(kutu(
                &format!("{} — {baslik}", app.icerik.ui("gorev")),
                VURGU,
            )),
        parcalar[0],
    );

    let duzenlenebilirler: Vec<usize> = satirlar
        .iter()
        .enumerate()
        .filter(|(_, s)| s.duzenlenebilir)
        .map(|(i, _)| i)
        .collect();
    let aktif_indeks = duzenlenebilirler.get(*aktif_satir).copied();
    let ic_kod_y = parcalar[1].height.saturating_sub(2);
    let toplam_kod_satiri = satirlar.len() as u16;
    let maks_kaydir = toplam_kod_satiri.saturating_sub(ic_kod_y);
    let temel_kaydir = match aktif_indeks {
        Some(idx) if ic_kod_y > 0 && toplam_kod_satiri > ic_kod_y => {
            (idx as u16).saturating_sub(ic_kod_y / 2).min(maks_kaydir)
        }
        _ => 0,
    };
    let kod_kaydir =
        (temel_kaydir as i32 + *kod_kaydir_farki as i32).clamp(0, maks_kaydir as i32) as u16;

    let kod_kutusu_basligi = if duzenlenebilirler.len() > 1 {
        app.icerik
            .ui("kod_alani_coklu")
            .replace("{aktif}", &(aktif_satir + 1).to_string())
            .replace("{toplam}", &duzenlenebilirler.len().to_string())
    } else {
        app.icerik.ui("kod_alani").to_string()
    };

    // Satır numarası ve " │ ▸ " öneki (8 sütun) sabit kalır; uzun kod satırları yatay kayar!
    let gorunur_kod_genisligi = parcalar[1].width.saturating_sub(11) as usize;
    let mut aktif_imlec_ofseti = 0u16;

    let kod_satirlari: Vec<Line> = satirlar
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let aktif = Some(i) == aktif_indeks;
            let gorunen_metin = if aktif {
                let (dilim, x) = yatay_dilimle(&s.metin, *imlec, gorunur_kod_genisligi);
                aktif_imlec_ofseti = x;
                dilim
            } else {
                let (dilim, _) = yatay_dilimle(&s.metin, 0, gorunur_kod_genisligi);
                dilim
            };
            let isaret = if aktif {
                "▸ "
            } else if s.duzenlenebilir {
                "▹ "
            } else {
                "  "
            };
            let (no_stil, kod_stil) = if s.duzenlenebilir {
                (
                    Style::default().fg(if aktif { VURGU } else { KOD }),
                    Style::default().fg(METIN).add_modifier(if aktif {
                        Modifier::BOLD | Modifier::UNDERLINED
                    } else {
                        Modifier::BOLD
                    }),
                )
            } else {
                (Style::default().fg(SOLUK), Style::default().fg(SOLUK))
            };
            Line::from(vec![
                Span::styled(format!("{:>3} │ {isaret}", i + 1), no_stil),
                Span::styled(gorunen_metin, kod_stil),
            ])
        })
        .collect();

    f.render_widget(
        Paragraph::new(kod_satirlari)
            .scroll((kod_kaydir, 0))
            .block(kutu(&kod_kutusu_basligi, KOD)),
        parcalar[1],
    );
    if app.arama.is_none()
        && app.ders_secici.is_none()
        && let Some(i) = aktif_indeks
        && i as u16 >= kod_kaydir
    {
        let x = parcalar[1].x + 1 + 8 + aktif_imlec_ofseti;
        let gorunen_satir = (i as u16) - kod_kaydir;
        let y = parcalar[1].y + 1 + gorunen_satir;
        if parcalar[1].width > 2 && y < parcalar[1].bottom().saturating_sub(1) {
            f.set_cursor_position(Position::new(
                x.min(parcalar[1].right().saturating_sub(2)),
                y,
            ));
        }
    }

    // Sonuç alanı
    let normal = Style::default().fg(METIN);
    match sonuc {
        Some(KodSonucu::Hata { ham, neden, cozum }) => {
            let ham_satirlar: Vec<Line<'static>> = ham
                .lines()
                .map(|l| {
                    let stil = if l.starts_with("error") {
                        Style::default().fg(HATA).add_modifier(Modifier::BOLD)
                    } else if l.starts_with("help") {
                        Style::default().fg(BILGI)
                    } else {
                        Style::default().fg(METIN)
                    };
                    Line::from(Span::styled(l.to_string(), stil))
                })
                .collect();

            let mut rehber_satirlar: Vec<Line<'static>> = Vec::new();
            rehber_satirlari_olustur(&mut rehber_satirlar, app, *cozum_acik, neden, cozum);
            let rehber_renk = if *cozum_acik { BILGI } else { KOD };

            if parcalar[2].width >= 82 {
                let alt_bolum = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([Constraint::Percentage(46), Constraint::Percentage(54)])
                    .split(parcalar[2]);
                // Her panel kendi içerik sınırına göre bağımsız kayar; kısa rehber asla yukarı kaybolmaz!
                let sol_kaydir = kaydirma_sinirla(app, &ham_satirlar, alt_bolum[0]);
                let sag_kaydir = kaydirma_sinirla(app, &rehber_satirlar, alt_bolum[1]);
                f.render_widget(
                    Paragraph::new(Text::from(ham_satirlar))
                        .wrap(Wrap { trim: false })
                        .scroll((sol_kaydir, 0))
                        .block(kutu(app.icerik.ui("derleyici_mesaji"), HATA)),
                    alt_bolum[0],
                );
                f.render_widget(
                    Paragraph::new(Text::from(rehber_satirlar))
                        .wrap(Wrap { trim: false })
                        .scroll((sag_kaydir, 0))
                        .block(kutu(app.icerik.ui("hata_rehberi"), rehber_renk)),
                    alt_bolum[1],
                );
            } else {
                let mut birlesik = rehber_satirlar;
                birlesik.push(Line::default());
                birlesik.extend(ham_satirlar);
                let kaydir = kaydirma_sinirla(app, &birlesik, parcalar[2]);
                f.render_widget(
                    Paragraph::new(Text::from(birlesik))
                        .wrap(Wrap { trim: false })
                        .scroll((kaydir, 0))
                        .block(kutu(app.icerik.ui("derleyici_mesaji"), rehber_renk)),
                    parcalar[2],
                );
            }
        }
        diger => {
            let mut s: Vec<Line<'static>> = Vec::new();
            let (kutu_basligi, renk) = match diger {
                None => {
                    s.push(Line::from(Span::styled(
                        app.icerik.ui("cikti_bekliyor_ipucu").to_string(),
                        Style::default().fg(SOLUK),
                    )));
                    (app.icerik.ui("cikti"), SOLUK)
                }
                Some(KodSonucu::Derleniyor) => {
                    s.push(Line::from(Span::styled(
                        app.icerik.ui("derleniyor").to_string(),
                        Style::default().fg(KOD),
                    )));
                    (app.icerik.ui("cikti"), KOD)
                }
                Some(KodSonucu::Basarili { cikti, esnek_not }) => {
                    if let Some(not) = esnek_not {
                        s.push(Line::from(Span::styled(
                            format!("✓ {not}"),
                            Style::default().fg(BASARI).add_modifier(Modifier::BOLD),
                        )));
                    } else {
                        s.push(Line::from(Span::styled(
                            format!("✓ {}", app.icerik.ui("basarili")),
                            Style::default().fg(BASARI).add_modifier(Modifier::BOLD),
                        )));
                    }
                    s.push(Line::default());
                    for l in cikti.lines() {
                        s.push(Line::from(Span::styled(
                            format!("  {l}"),
                            Style::default().fg(KOD),
                        )));
                    }
                    s.push(Line::default());
                    s.extend(bicimle(basari, normal));
                    s.push(Line::default());
                    s.push(Line::from(Span::styled(
                        app.icerik.ui("devam_et").to_string(),
                        Style::default().fg(SOLUK),
                    )));
                    (app.icerik.ui("cikti"), BASARI)
                }
                Some(KodSonucu::CiktiYanlis {
                    cikti,
                    beklenen,
                    neden,
                    cozum,
                }) => {
                    s.push(Line::from(Span::styled(
                        app.icerik.ui("cikti_beklenmedik").to_string(),
                        Style::default().fg(HATA).add_modifier(Modifier::BOLD),
                    )));
                    for l in cikti.lines() {
                        s.push(Line::from(Span::styled(
                            format!("  {l}"),
                            Style::default().fg(KOD),
                        )));
                    }
                    if !beklenen.is_empty() {
                        s.push(Line::from(vec![
                            Span::styled(
                                format!("{}: ", app.icerik.ui("beklenen")),
                                Style::default().fg(SOLUK),
                            ),
                            Span::styled(beklenen.clone(), Style::default().fg(BASARI)),
                        ]));
                    }
                    s.push(Line::default());
                    rehber_satirlari_olustur(&mut s, app, *cozum_acik, neden, cozum);
                    (
                        app.icerik.ui("cikti"),
                        if *cozum_acik { BILGI } else { HATA },
                    )
                }
                Some(KodSonucu::Sistem(e)) => {
                    s.push(Line::from(Span::styled(
                        e.clone(),
                        Style::default().fg(HATA),
                    )));
                    (app.icerik.ui("cikti"), HATA)
                }
                Some(KodSonucu::Hata { .. }) => unreachable!(),
            };
            let kaydir = kaydirma_sinirla(app, &s, parcalar[2]);
            f.render_widget(
                Paragraph::new(Text::from(s))
                    .wrap(Wrap { trim: false })
                    .scroll((kaydir, 0))
                    .block(kutu(kutu_basligi, renk)),
                parcalar[2],
            );
        }
    }
}
