<div align="center">

# 🦀 Rust'ı Yaparak Öğren (İnteraktif Terminal Eğitmeni)

**Hiç programlama bilmeyen birini elektriğin varlığı (`1`) ve yokluğundan (`0`) başlatıp, tamamen terminalin içinde gerçek `rustc` derleyicisiyle Rust öğreten açık kaynaklı eğitim platformu.**

[![Rust 2024](https://img.shields.io/badge/Rust-2024%20Edition-orange?logo=rust)](https://www.rust-lang.org/)
[![Built with Ratatui](https://img.shields.io/badge/TUI-Ratatui-blue)](https://ratatui.rs/)
[![Dersler](https://img.shields.io/badge/M%C3%BCfredat-24%20Ders-brightgreen)](#--temel-özellikler)
[![Diller](https://img.shields.io/badge/Diller-T%C3%BCrk%C3%A7e%20%7C%20English-purple)](#--temel-özellikler)
[![Lisans: MIT](https://img.shields.io/badge/Lisans-MIT-yellow.svg)](LICENSE)

[English](README.md) | **Türkçe**

</div>

---

## 📦 Kurulum (Hiç Rust Kurmamış Olanlar İçin Adım Adım)

Bu uygulama yazdığın her satırı bilgisayarındaki **gerçek Rust derleyicisiyle (`rustc`)** derleyip çalıştırır. Bilgisayarında henüz Rust kurulu değilse tek seferlik şu adımları izle:

### 1. Windows İçin Kurulum
1. **https://rustup.rs** adresine git ve **`rustup-init.exe`** dosyasını indirip çalıştır.
2. **Önemli (`link.exe` Hatası Almamak İçin):** Kurulum ekranı Microsoft C++ derleme araçlarının (*Visual Studio C++ Build Tools*) eksik olduğunu söylerse, sunduğu otomatik kurulum seçeneğini onayla (veya açılan Visual Studio Installer ekranında **"Desktop development with C++"** kutucuğunu işaretleyip kur). Rust, Windows'ta `.exe` üretebilmek için bu bağlayıcıya ihtiyaç duyar.
3. Kurulum bitince açık terminal pencerelerini kapatıp yeniden aç.

### 2. macOS ve Linux İçin Kurulum
1. Terminalde şu komutu çalıştır:
   ```sh
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```
2. Derleyici bağlayıcısı yoksa macOS'ta `xcode-select --install`, Ubuntu/Debian tabanlı Linux'ta `sudo apt install build-essential` komutunu bir kez çalıştır.

---

## ✨ Temel Özellikler

1. **Sıfırdan Zirveye 24 Derslik Tam Müfredat (`00` – `23`):**
   * *Rust Programlama Dili* kitabını temel alarak; bilgisayar donanımı (CPU, RAM, Varlık & Yokluk), terminal ve bayraklar, program anatomisi (`fn main`), değişkenler (`let`, `mut`, `const`, `shadowing`), veri tipleri, fonksiyonlar, kontrol akışı, **Sahiplik (`Ownership`)**, **Referanslar & Ödünç Alma (`Borrowing`)**, `struct` & `impl`, `enum` / `Option` & `match`, `Vec` & `HashMap`, `Result` & `?` hata yönetimi, Jenerikler / `trait` / Yaşam Süreleri (`'a`), kapanışlar / yineleyiciler / otomatik testler ve modüllere kadar uzanır.
   * Her ana konu bloğunun sonunda yer alan **5 özel `🧩 Ara Ders`**, final öncesi tüm konuları içeren **`🕵️ Sıralı Hata Avı`**, **`✏️ Boşluk Doldurma Atölyesi`** ve 15+ farklı kodlama stilini kabul eden **`🏆 Bitirme Projesi: Sipariş Motoru`** ile tam uygulamalı öğrenme sunar!
2. **Önce "Neden?", Sonra "Nasıl?" (2 Aşamalı Hata Rehberi):**
   * Yazılan her kod satırı izole bir geçici dizinde **gerçek `rustc --error-format=json`** ile derlenir; 5 saniye çalışma zaman aşımı ve 64 KB boru kilidi (pipe deadlock) koruması sayesinde sonsuz döngüler terminali kilitlemez.
   * Hata çıktığında sol panelde gerçek hayatta karşılaşacağın **orijinal İngilizce derleyici mesajı**, sağ panelde ise **yalnızca hatanın NEDEN çıktığı** gösterilir.
   * Çözüm yolları gizlidir; kullanıcı nedeni kavradıktan sonra **`[Tab]`** (veya **`[F2]`**) tuşuna bastığında çözüm stratejileri en üstte açılır.
3. **Akıllı Çıktı Doğrulaması:**
   * Metin yazdırma görevlerinde büyük/küçük harf veya noktalama farklarını (*`"Merhaba, Rust!"`* yerine *`"merhaba dünya"`* vb.) kelime sınırı ve sayısal doğruluk korunarak algılar; *"Farklı yazmışsın ama mantık doğru, olur!"* diyerek kabul eder. Matematiksel, ondalıklı (`12.5`) ve işaretli (`-5`) değerlerde ise tam sayısal eşleşme zorunludur.
4. **Akışı Bozmayan Sağ Üst Arama Çubuğu (`/` veya `Ctrl+F`):**
   * Herhangi bir kavramı, komutu, bayrağı veya hata kodunu unuttuğunda sağ üstteki arama çubuğuna yazarsın; aradığın konunun **`↺ Kısa Tekrar`** özeti bulunduğun adım ile bir sonraki adımın tam arasına dinamik olarak eklenir!
5. **Dahili Türkçe & İngilizce Dil Desteği (`locales/<dil>/`):**
   * İlk açılışta terminal içinde **Dil Seçim Ekranı (`English` / `Türkçe`)** açılır ve tercihin hatırlanır. İstediğin zaman `--lang en` veya `--lang tr` ile doğrudan dilediğin dilde başlatabilir, yeni bir dil eklemek için `locales/en/` klasörünü kopyalayabilirsin.

---

## 🚀 Çalıştırma ve Komut Satırı Seçenekleri (CLI)

* **Hazır Windows Sürümü:** [**Releases**](https://github.com/kinaut/learn-rust/releases) sayfasından en son `.zip` paketini indirip `rust-ogrenme.exe` dosyasını çalıştırabilirsin.
* **Kaynak Koddan Windows:** Doğrudan **`calistir.bat`** dosyasına çift tıkla veya PowerShell/CMD'de `.\calistir.bat` çalıştır.
* **Linux / macOS:** `./calistir.sh` veya `cargo run --release` çalıştır.

Komut satırı bayrakları (gerçek dünya standartlarına uygun olarak İngilizce):

```text
--lang <code>        İçerik dili (ör: --lang tr, --lang en)
--lesson <n>         Doğrudan <n> numaralı dersten başla (örn: .\calistir.bat --lesson 9)
--reset              Kaydedilmiş ilerlemeyi ve dil tercihini sıfırla
--content <dir>      Gömülü içerik yerine diskteki bir `locales` klasörünü canlı yükle
--list-langs         Mevcut dilleri listele
-h, --help           Yardım bilgisini göster
-V, --version        Sürüm bilgisini göster
```

---

## ⌨️ Tuş Kısayolları

| Ekran / Mod | Tuşlar |
| :--- | :--- |
| **Anlatım & Kısa Tekrar** | `[Enter]` devam · `[←]` geri · `[↑↓]` kaydır · `[Ctrl+L]` ders seç · `[/]` ara · `[q]` çıkış |
| **Çoktan Seçmeli Soru** | `[↑↓]` veya `[1-9]` seç · `[Enter]` cevapla / devam · `[←]` geri · `[Ctrl+L]` ders seç · `[/]` ara · `[q]` çıkış |
| **Kod & Komut Yazma** | `[Enter]` derle ve çalıştır · **`[Tab / F2]` çözüm yollarını aç/kapat** · `[↑↓]` düzenlenebilir satır seç · `[Alt+↑↓]` uzun kodu serbest kaydır · `[Home]` akıllı satır başı · `[Ctrl+←/→]` kelime atla · `[Ctrl+U]` satırı temizle · `[Ctrl+R]` adımı sıfırla · `[Ctrl+S]` kodu `.rs` olarak kaydet · `[Ctrl+L]` ders seç · `[Ctrl+B / Alt+←]` geri · `[Ctrl+F]` ara · `[Ctrl+Q]` çıkış |
| **Sağ Üst Arama** | Yazmaya başla · `[↑↓]` sonuç seç · `[Enter]` araya Kısa Tekrar ekle · `[Esc]` kapat |

---

## 🧪 Testleri ve Kalite Denetimini Çalıştırma

Windows'ta `test_et.bat`, Linux/macOS'ta `./test_et.sh` veya doğrudan Cargo ile çalıştırabilirsin:

```powershell
cargo clippy --all-targets -- -D warnings
cargo test
```

## 🤝 Katkıda Bulunma

Hata bildirmek, yeni ders önermek veya başka bir dile çeviri eklemek için [CONTRIBUTING.md](CONTRIBUTING.md) rehberine göz atabilirsin.

## 📄 Lisans

Bu proje [MIT Lisansı](LICENSE) altında açık kaynak olarak lisanslanmıştır.
