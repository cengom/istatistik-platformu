# Kurulum paketleri

Paketler GitHub Actions'taki **Kurulum paketleri** iş akışıyla
(`.github/workflows/release.yml`) üretilir.

## Paket üretmek

- **Deneme paketi:** GitHub → Actions → "Kurulum paketleri" → *Run workflow*.
  Bitince çalışmanın sayfasındaki **Artifacts** bölümünden indirilir.
- **Sürüm:** `apps/desktop/src-tauri/tauri.conf.json` içindeki `version`
  artırılır, ardından aynı sürüm etiketi gönderilir (ör. `v0.2.0`). Paketler
  bu etiketle **taslak** GitHub sürümüne eklenir; kontrol edildikten sonra
  sürüm elle yayımlanır.

| Sistem | Dosya | Not |
| --- | --- | --- |
| macOS 11 ve üstü | `.dmg` | Apple Silicon (M1 ve sonrası) ve Intel için tek paket |
| Windows 10/11 | `…-setup.exe` | Türkçe kurulum sihirbazı, yönetici yetkisi istemez (önerilen) |
| Windows 10/11 | `.msi` | Kurumsal dağıtım (Intune, GPO) için; sihirbaz İngilizcedir |

Windows'ta uygulama WebView2'yi kullanır. Windows 11'de hazır gelir;
eksikse kurulum onu internetten indirir.

## İmzasız paketlerde görülen uyarılar

Paketler henüz **imzasızdır**. Kurulum çalışır, ancak işletim sistemi uyarı
gösterir:

- **macOS:** İlk açılışta "geliştirici doğrulanamadı" uyarısı çıkar. Uygulama
  Finder'da sağ tıklanıp **Aç** seçilir ve uyarıda yeniden **Aç** denir. Bu bir
  kez yapılır. Sistem Ayarları → Gizlilik ve Güvenlik → "Yine de aç" da
  aynı işi görür.
- **Windows:** SmartScreen "Windows bilgisayarınızı korudu" der. **Ek bilgi**
  → **Yine de çalıştır** seçilir.

## Müşteriye dağıtım için imzalama (karar bekliyor)

Uyarısız kurulum için kod imzalama gerekir. Bunlar ücretli hesap ve sertifika
ister, bu yüzden ürün sahibinin kararıyla eklenecek:

- **macOS:** Apple Developer Program üyeliği (yıllık ücretli). "Developer ID
  Application" sertifikası ve noterleme (notarization). İş akışına
  `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`,
  `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` gizli değerleri eklenir.
- **Windows:** Kod imzalama sertifikası (OV/EV) ya da Azure Trusted Signing.
  Sertifika bilgileri gizli değer olarak eklenir ve `tauri.conf.json`
  `bundle.windows` altında imzalama ayarı yapılır.

Gizli değerler depoya yazılmaz; yalnız GitHub → Settings → Secrets bölümüne
girilir.

Ürün adı kesinleşince `productName`, pencere başlığı ve `identifier`
(`tauri.conf.json`) birlikte değiştirilmelidir. `identifier` sürüm
yayımlandıktan sonra değiştirilirse kullanıcı ayarları yeni uygulamaya
taşınmaz.
