<p align="center">
  <img src="docs/icon-256.png" width="112" alt="Prizma simgesi: altından gökkuşağı ışığı vuran bir klavye tuşu" />
</p>

<h1 align="center">Prizma</h1>

<p align="center">
  <b>Redragon K617 Fizz klavye için açık kaynak RGB ışık programı (Windows)</b><br/>
  Klavyenin 20 hazır efekti renk, hız ve parlaklık ayarıyla; üstüne canlı tuş tuş efektler:<br/>
  müziğe tepki, ekran rengi, yazarken tepki ve katmanlı efekt editörü.
</p>

<p align="center">
  <a href="https://github.com/Guidin9/prizma/releases/latest"><img alt="İndir" src="https://img.shields.io/github/v/release/Guidin9/prizma?label=indir&sort=semver&color=8f7bff"></a>
  <img alt="Windows 10/11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-3dd6ff">
  <a href="LICENSE"><img alt="Lisans: GPL-3.0" src="https://img.shields.io/badge/lisans-GPL--3.0-4dff91"></a>
  <a href="README.md"><img alt="English" src="https://img.shields.io/badge/README-English-ff3d6e"></a>
</p>

<p align="center">
  <img src="docs/k617-demo.webp" width="560" alt="Prizma'nın canlı efektleriyle çalışan Redragon K617 Fizz: ateş, gökkuşağı dalgası, sonra aurora katmanının üstünde kırmızı WASD" /><br/>
  <sub>Gerçek klavyede Prizma'nın canlı efektleri: ateş, gökkuşağı dalgası ve aurora üstünde kırmızı WASD katmanı.<br/>
  Masa üstü web kamerasıyla çekildi; kamera LED'leri soluk gösteriyor. Gerçekte renkler çok daha canlı, hareket daha akıcı.</sub>
</p>

![Prizma ışık ekranı: Redragon K617 Fizz üzerinde gökkuşağı dalgası ve yanında efekt listesi](docs/screenshot-lighting.png)

Prizma, Redragon K617'nin resmî yazılımına küçük ve açık kaynak bir alternatif. Klavyeyle doğrudan
USB HID üzerinden konuşur, firmware'e dokunmaz; penceresi kapalıyken sistem tepsisinde birkaç
MB RAM ile çalışır.

## Özellikler

**Klavyenin kendi efektleri** (klavyede saklanır, Prizma kapalıyken de çalışır)

- K617 Fizz'in 20 hazır efektinin hepsi: Sabit, Nefes, Gökkuşağı, Uçup giden, Yağmur damlaları,
  Gökkuşağı çarkı, Parlayan halkalar, Yıldız pırıltısı, Kaybolan gölge, Retro yılan, Neon akış,
  Tepki, Sinüs dalgası, Tarama, Yel değirmeni, Renkli şelale, Çiçek açma, Dönen fırtına, Çarpışma,
  Mükemmel ve Kapalı. (Resmî yazılımdaki İngilizce adları: Fixed on, Respire, Rainbow, Flash away,
  Raindrops, Rainbow wheel, Ripples shining, Stars twinkle, Shadow disappear, Retro snake, Neon
  stream, Reaction, Sine wave, Retinue scanning, Rotating windmill, Colorful waterfall, Blossoming,
  Rotating storm, Collision, Perfect.)
- Tek renk ya da çok renk, 5 hız, 5 parlaklık kademesi, ters yön.
- Her efekt kendi rengini, hızını ve parlaklığını hatırlar; klavye de böyle saklar.
- Ayar klavyenin iki tuş profiline birden yazılır; profil değişince (ör. Fn kilidi katmanı) ışık
  değişmez.
- Ön izlemeler gerçek klavyenin kamera görüntülerine göre modellendi. Yalnızca tuşa basınca çalışan
  efektlerin (Uçup giden, Parlayan halkalar, Tepki, Mükemmel) açıklamasında bu yazar, çünkü yazmazsan
  karanlık kalırlar.

**Canlı efektler** (Prizma 60 fps çizer, klavyeye tuş tuş gönderir; efekte tıklayınca klavyede başlar)

- Tuş tuş boya: renk seç, ekrandaki tuşlara tıkla ya da üzerlerinde sürükle; her tuş kendi renginde.
- Animasyonlar: düz renk, gökkuşağı dalgası (7 yön), sarmal, aurora, plazma, nefes gradyanı,
  yıldız tozu, Matrix yağmuru, ateş.
- Müzik: spektrum, bas vuruşu ve ses seviyesi; bilgisayarda ne çalıyorsa ona tepki verir
  (WASAPI loopback, mikrofon kullanılmaz).
- Ekran rengi: ekranın her bölgesinin rengi altındaki tuşlara geçer (Ambilight benzeri).
- Yazarken tepki: dalga, iz (tuş basılı kaldıkça yanar) ve ısı haritası.
- Sistem göstergeleri: işlemci, ekran kartı ya da bellek doluluğu tuşlarda çubuk olarak görünür.
- Katmanlı editör: efektleri üst üste koy, her katmanı belli tuşlarla sınırla (WASD, rakamlar,
  harfler, kenar tuşları, boşluk ya da klavyede tıklayarak seçtiğin tuşlar), karıştırma modu
  (üstüne, parlat, aydınlat) ve opaklık seç; geri alma var.
- Sahneler: yaptığın ışığı adıyla kaydet, hazır sahnelerle başla ya da sahneyi kısa bir kodla paylaş.
  Bir sahne ötekine yumuşakça geçer.
- Otomatik sahneler: program öndeyken ya da günün belli saatlerinde (örneğin 22:00-07:00 arası kısık bir
  sahne). Sonra önceki ışık geri gelir.
- Durum ışıkları (varsayılan olarak kapalı): ses değişirken rakam sırasında seviye, mikrofon Windows'ta
  kapalıyken kırmızı M, Caps Lock açıkken beyaz Caps.

![Prizma'da tuş tuş boyama: mavi klavye, kırmızı WASD, sarı QERF](docs/screenshot-paint.png)

![Prizma katmanlı editör: aurora üstünde kırmızı WASD](docs/screenshot-layers.png)

**Diğerleri**

- K617'nin LED'lerine göre renk düzeltmesi: mavi LED'ler kırmızı ve yeşilden çok daha güçlü ve
  klavye LED'leri gama eğrisi olmadan sürüyor; düz ekran renkleri soluk görünür (sıcak sarı beyaza
  döner). Prizma ikisini de düzeltir; değerler gerçek klavyede gözle ayarlandı.
- Türkçe Q (ISO) ve ABD (ANSI) dizilim; efektler her tuşun gerçek yerine göre hesaplanır.
- Türkçe ve İngilizce arayüz (Windows diline uyar, Ayarlar'dan değiştirilebilir).
- Açık ve koyu arayüz.
- Işık ekranla birlikte sönebilir (varsayılan olarak açık), Windows kilitliyken ya da bir süre
  dokunulmayınca sönebilir (ikisi de varsayılan olarak kapalı). Yeri: *Ayarlar → Işığın sönmesi*.
- Sahneler, parlaklık ve ışığı kapatma tepsi simgesinde; Windows ile başlar (Ayarlar'dan kapatılabilir). Son canlı efekt, sen durdurana
  kadar bilgisayar yeniden açılınca ya da klavye yeniden takılınca kaldığı yerden sürer.
- Kaynak dostu: pencereyi kapatınca arayüz tamamen kapanır. Release sürümünde ölçüldü: tepside,
  canlı efekt çalışırken yaklaşık 3 MB özel bellek; ışık dururken ölçülebilir işlemci kullanımı yok. Tuş
  dinleyici, ses ve ekran yakalama yalnızca bir efekt isteyince çalışır.

## İndirme ve kurulum

1. [Son sürümden](https://github.com/Guidin9/prizma/releases/latest)
   **`Prizma_<sürüm>_x64-setup.exe`** (ya da `.msi`) dosyasını indir.
2. Çalıştır. Kurulum dosyası imzalı olmadığı için Windows SmartScreen uyarı verebilir:
   *Ek bilgi → Yine de çalıştır*.
3. Prizma'yı kullanırken resmî Redragon yazılımını kapat; ikisi aynı USB arayüzünü kullanır.

Windows 10 ya da 11 (64 bit) gerekir. WebView2 eksikse kurulum onu indirir (Windows 11'de hazır gelir).

## Uyumluluk

| Klavye | Durum |
|---|---|
| Redragon K617 Fizz, kablolu (USB `258A:0049`, SinoWealth SH68F90A), Türkçe Q (ISO) | Denendi |
| Redragon K617 Fizz, ABD ANSI | Dizilim resmî yazılımın tuş haritasından alındı; donanımda henüz denenmedi |
| Tuş tuş ışık USB kanalı olmayan K617 (`Col08` yok, `0102` USB sürümünde görüldü, bkz. [#1](https://github.com/Guidin9/prizma/issues/1)) | Yalnızca hazır efektler; canlı efekt ve sahne yok. USB kayıtlarına göre yapıldı, donanımda henüz doğrulanmadı |
| Diğer Redragon modelleri | Desteklenmiyor |

## Sık sorulanlar

**Redragon K617'nin resmî yazılımı yerine kullanılabilecek bir program var mı?**
Evet. Prizma, Windows'ta K617 Fizz için ücretsiz ve açık kaynak bir alternatif. Hazır efektleri
ayarlar; resmî uygulamada olmayan müziğe tepki, ekran rengi ve katmanlı tuş tuş ışık gibi canlı
efektler ekler.

**K617 Fizz'in RGB ışığını resmî uygulama olmadan nasıl değiştiririm?**
Prizma'yı kur, *Işık* bölümünde *Klavyenin kendi efektleri*nden birini seç, renk, hız ve parlaklığı
ayarla. Ayar klavyede saklanır; Prizma'yı kapatınca ya da klavyeyi başka bilgisayara takınca da kalır.

**K617 Fizz'in ışığı müziğe tepki verebilir mi?**
Evet, Prizma'nın canlı efektleriyle (*Işık → Müzik*): spektrum, bas vuruşu ya da ses seviyesi.
Canlı efektler Prizma çalışırken (tepside de) sürer; yeniden başlatınca ya da klavyeyi çıkarıp
takınca kendiliğinden geri gelir.

**K617 Fizz tuşları tek tek boyamayı destekliyor mu?**
Klavyenin yazılım sürümüne bağlı. USB sürümü `0103` olanlar destekliyor; canlı efektler ve katmanlar
bunu kullanır. `0102`'de bu USB kanalı yok, orada yalnızca hazır efektler çalışır. Şimdiye kadar bu iki
sürümü gördük ve kablolu K617 için resmî bir yazılım güncellemesi bulamadık. *Ayarlar → Tanı bilgisini
kopyala* seninkinde kanalın olup olmadığını gösterir.

**K617'de sarı neden beyaz görünüyor?**
Klavye LED'leri doğrusal sürüyor ve mavisi güçlü; sıcak renklerdeki az miktardaki mavi birkaç kat
fazla parlak çıkıyor. Prizma renkleri göndermeden önce gama ve mavi dengesiyle düzeltir.

**Klavyenin ışığı kendiliğinden sönüyor, neden?**
Varsayılan olarak ışık yalnızca ekran kapalıyken söner. *Ayarlar → Işığın sönmesi* altında kilit ekranı
için bir anahtar ve bilgisayara dokunulmadığında çalışan bir süre ayarı da var.

**Bazı efektler karanlık kalıyor, klavye mi bozuk?**
Hayır. Uçup giden, Parlayan halkalar, Tepki ve Mükemmel yalnızca tuşa basınca yanar.

**Prizma klavyeme zarar verebilir mi?**
Prizma firmware'e hiç yazmaz. Resmî yazılımın yazdığı ayar bloklarını yazar, önce okur ve yalnızca
gereken baytları değiştirir. Canlı efektler klavyeye hiç kaydedilmez.

## Gizlilik

- İnternet bağlantısı yok, telemetri yok, hesap yok.
- Tuşa tepki veren efektler hangi *tuş konumuna* basıldığını bilmek için pasif bir Windows klavye
  kancası kullanır. Yazdığın hiçbir şey saklanmaz, kaydedilmez, bir yere gönderilmez; kanca yalnızca
  böyle bir efekt gösterilirken vardır.
- Müzik efektleri yalnızca bilgisayarın çaldığı sesin şiddetini okur (mikrofon yok). Ekran rengi,
  ekranın bellekte küçültülmüş bir görüntüsünü okur (yaklaşık 120×67 piksel).

## Kaynaktan derleme

```
npm install
npm run tauri dev      # geliştirme
npm run tauri build    # kurulum dosyaları: src-tauri/target/release/bundle
```

Gerekenler: Node.js, Rust (MSVC), Visual Studio Build Tools, WebView2.

## Sırada

- Tuş atama ve makro

## Teşekkür

- Protokol araştırması: [fizzctl](https://github.com/ayoubdya/fizzctl) (MIT) ve klavye
  firmware'inin kendi analizimiz.
- Araştırmada kullanılan flaş aracı: [sinowisp](https://github.com/karstx/sinowisp).

Redragon ve K617 Fizz, sahiplerinin markalarıdır. Prizma bağımsız bir projedir; Redragon ile
bağlantılı değildir ve onun tarafından onaylanmamıştır.

## Lisans

GPL-3.0-or-later. Ayrıntılar `LICENSE` dosyasında.
