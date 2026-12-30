// Interface language. Templates that call `t()` re-render when the language changes, because
// `t()` reads the reactive `i18n.lang`.

export type Lang = 'tr' | 'en';
/** A text in both languages (catalogue entries keep their translations next to their data). */
export type L = { tr: string; en: string };

function initial(): Lang {
  try {
    const v = localStorage.getItem('prizma.lang');
    if (v === 'tr' || v === 'en') return v;
  } catch {
    /* storage unavailable */
  }
  return (navigator.language || '').toLowerCase().startsWith('tr') ? 'tr' : 'en';
}

export const i18n = $state({ lang: initial() });

export function setLang(lang: Lang) {
  i18n.lang = lang;
  try {
    localStorage.setItem('prizma.lang', lang);
  } catch {
    /* storage unavailable */
  }
  document.documentElement.lang = lang;
}

/** Pick the current language from a two-language text. */
export const tx = (l: L) => l[i18n.lang];

/** A share of 1 as a percentage, the way the language writes it. */
export const pct = (v: number) => (i18n.lang === 'tr' ? `%${Math.round(v * 100)}` : `${Math.round(v * 100)}%`);

const dict = {
  'nav.sections': { tr: "Bölümler", en: "Sections" },
  'nav.light': { tr: "Işık", en: "Lighting" },
  'nav.scenes': { tr: "Sahneler", en: "Scenes" },
  'nav.auto': { tr: "Otomatik", en: "Automatic" },
  'nav.settings': { tr: "Ayarlar", en: "Settings" },
  'bar.connected': { tr: "K617 bağlı", en: "K617 connected" },
  'bar.connectedLock': { tr: "K617 bağlı, Fn kilidi açık", en: "K617 connected, Fn lock on" },
  'bar.notFound': { tr: "Klavye bulunamadı", en: "Keyboard not found" },
  'bar.lockHint': { tr: "Fn kilidi: klavyenin ikinci tuş profili", en: "Fn lock: the keyboard's second key profile" },
  'bar.minimize': { tr: "Küçült", en: "Minimize" },
  'bar.maximize': { tr: "Büyüt", en: "Maximize" },
  'bar.toTray': { tr: "Tepsiye küçült", en: "Close to tray" },
  'bar.toTrayHint': { tr: "Prizma tepside çalışmaya devam eder", en: "Prizma keeps running in the tray" },
  'st.plugIn': { tr: "Klavyeyi tak, Prizma kendisi bulur.", en: "Plug in the keyboard; Prizma finds it on its own." },
  'st.cannotOpen': { tr: "Klavye açılamadı: {e}", en: "Could not open the keyboard: {e}" },
  'st.off': { tr: "Işık kapalı.", en: "The light is off." },
  'st.idle': { tr: "Uzun süredir dokunulmadığı için ışık kapandı.", en: "The light went off because nothing was touched for a while." },
  'st.program': { tr: "{exe} açık olduğu için \"{scene}\" sahnesi gösteriliyor.", en: "Showing the scene \"{scene}\" because {exe} is in front." },
  'st.time': { tr: "Saat kuralı \"{scene}\" sahnesini gösteriyor. Bitiş {t}.", en: "Showing \"{scene}\" on schedule until {t}." },
  'st.layer': { tr: "{name} katmanı. {desc}", en: "{name} layer. {desc}" },
  'st.nLayers': { tr: "{n} katman", en: "{n} layers" },
  'st.audio': { tr: "Bilgisayardan çıkan sese göre değişir. Müzik ya da video aç.", en: "Follows the sound your PC plays. Start some music or a video." },
  'st.paint': { tr: "Tuşlara tıkla ya da üzerlerinde sürükle.", en: "Click keys or drag across them." },
  'st.done': { tr: "Bitti", en: "Done" },
  'fx.all': { tr: "Hepsi", en: "All" },
  'fx.fav': { tr: "Favoriler", en: "Favourites" },
  'fx.hw': { tr: "Klavyenin kendi efektleri", en: "The keyboard's own effects" },
  'fx.find': { tr: "Efekt ara", en: "Find an effect" },
  'fx.noLive': { tr: "Bu K617 sürümünde tuşları tek tek boyayan USB kanalı yok. Bu yüzden canlı efektler ve sahneler çalışmaz. Redragon bunun için bir güncelleme yayımlamadı. Klavyenin kendi efektleri aşağıda.", en: "This K617 revision has no USB channel for colouring keys one by one, so live effects and scenes cannot run. Redragon has not published an update for this. The keyboard's own effects are below." },
  'fx.none': { tr: "Bu adla efekt yok.", en: "No effect with that name." },
  'fx.addFav': { tr: "Favorilere ekle", en: "Add to favourites" },
  'fx.removeFav': { tr: "Favorilerden çıkar", en: "Remove from favourites" },
  'fx.failed': { tr: "Klavyeye yazılamadı: {e}", en: "Could not write to the keyboard: {e}" },
  'c.colour': { tr: "Renk", en: "Colour" },
  'c.edit': { tr: "Renkleri düzenle", en: "Edit colours" },
  'c.multi': { tr: "Çok renkli", en: "Multicolour" },
  'c.own': { tr: "Kendi rengini seç", en: "Pick your own colour" },
  'c.add': { tr: "Renk ekle", en: "Add a colour" },
  'c.remove': { tr: "Son rengi çıkar", en: "Remove the last colour" },
  'c.brush': { tr: "Fırça", en: "Brush" },
  'c.eraser': { tr: "Silgi", en: "Eraser" },
  'c.paintAll': { tr: "Hepsini boya", en: "Paint all" },
  'c.clear': { tr: "Temizle", en: "Clear" },
  'c.direction': { tr: "Yön", en: "Direction" },
  'c.normal': { tr: "Normal", en: "Normal" },
  'c.reverse': { tr: "Ters", en: "Reversed" },
  'c.speed': { tr: "Hız", en: "Speed" },
  'c.size': { tr: "Boyut", en: "Size" },
  'c.brightness': { tr: "Parlaklık", en: "Brightness" },
  'c.layers': { tr: "Katmanlar", en: "Layers" },
  'c.undo': { tr: "Geri al", en: "Undo" },
  'fx.hwShort': { tr: "Klavyenin kendisi", en: "Built in" },
  'c.off': { tr: "Işığı kapat", en: "Turn the light off" },
  'c.on': { tr: "Işığı aç", en: "Turn the light on" },
  'lp.add': { tr: "Katman ekle", en: "Add layer" },
  'lp.hide': { tr: "Katmanı gizle", en: "Hide layer" },
  'lp.show': { tr: "Katmanı göster", en: "Show layer" },
  'lp.up': { tr: "Yukarı taşı", en: "Move up" },
  'lp.down': { tr: "Aşağı taşı", en: "Move down" },
  'lp.remove': { tr: "Katmanı sil", en: "Delete layer" },
  'lp.where': { tr: "Hangi tuşlarda", en: "On which keys" },
  'lp.allKeys': { tr: "Bütün klavye", en: "Whole keyboard" },
  'lp.nKeys': { tr: "{n} tuş", en: "{n} keys" },
  'lp.pick': { tr: "Klavyeden seç", en: "Pick on the keyboard" },
  'lp.blend': { tr: "Alttaki katmanla", en: "With the layer below" },
  'lp.opacity': { tr: "Opaklık", en: "Opacity" },
  'sc.title': { tr: "Sahneler", en: "Scenes" },
  'sc.saveHint': { tr: "Şu an ayarladığın ışığı bir adla sakla.", en: "Keep the light you have set up now under a name." },
  'sc.name': { tr: "Sahne adı", en: "Scene name" },
  'sc.save': { tr: "Sahneyi kaydet", en: "Save scene" },
  'sc.saved': { tr: "\"{name}\" kaydedildi.", en: "Saved \"{name}\"." },
  'sc.update': { tr: "Değişikliği kaydet", en: "Save changes" },
  'sc.taken': { tr: "Bu adla bir sahne var.", en: "There is already a scene with this name." },
  'sc.replace': { tr: "Üstüne yaz", en: "Replace it" },
  'sc.rename': { tr: "Adını değiştir", en: "Rename" },
  'sc.renamed': { tr: "Yeni adı \"{name}\".", en: "Now called \"{name}\"." },
  'sc.ok': { tr: "Tamam", en: "OK" },
  'sc.changed': { tr: "{name}, değişti", en: "{name}, changed" },
  'sc.copy': { tr: "Kodu kopyala", en: "Copy code" },
  'sc.copied': { tr: "\"{name}\" kodu kopyalandı. Arkadaşına yapıştırıp gönderebilirsin.", en: "Copied the code of \"{name}\". Paste it to a friend." },
  'sc.delete': { tr: "Sil", en: "Delete" },
  'sc.confirm': { tr: "Silinsin", en: "Delete it" },
  'sc.deleted': { tr: "\"{name}\" silindi.", en: "Deleted \"{name}\"." },
  'sc.paste': { tr: "Sahne kodunu yapıştır", en: "Paste a scene code" },
  'sc.add': { tr: "Koddan ekle", en: "Add from code" },
  'sc.badCode': { tr: "Bu bir Prizma sahne kodu değil. Kodun tamamını kopyaladığından emin ol.", en: "This is not a Prizma scene code. Make sure you copied all of it." },
  'sc.none': { tr: "Henüz sahne yok. Işık sekmesinde bir efekt ayarla, sonra burada kaydet.", en: "No scenes yet. Set up an effect under Lighting, then save it here." },
  'au.programs': { tr: "Programa göre sahne", en: "A scene for each program" },
  'au.programsHint': { tr: "Program öndeyken sahnesi gösterilir. Başka pencereye geçince önceki ışık geri gelir.", en: "The scene shows while the program is in front. The light you had before comes back when you switch away." },
  'au.times': { tr: "Saate göre sahne", en: "A scene for a time of day" },
  'au.timesHint': { tr: "Bu saatler arasında sahnesi gösterilir. Sen başka bir ışık seçersen o gün seninki kalır. Programın sahnesi önce gelir.", en: "The scene shows between these times. If you pick another light, yours stays for that day. A program's scene goes first." },
  'au.from': { tr: "Başlangıç", en: "From" },
  'au.to': { tr: "Bitiş", en: "To" },
  'au.status': { tr: "Durum ışıkları", en: "Status lights" },
  'au.statusHint': { tr: "Canlı ışığın üstünde, yalnızca gerektiğinde yanar.", en: "On top of the live light, only when there is something to show." },
  'au.volume': { tr: "Ses değişince rakam tuşlarında seviyeyi göster", en: "Show the level on the number keys when the volume changes" },
  'au.mic': { tr: "Mikrofon Windows'ta kapalıyken M tuşunu kırmızı yak", en: "Light M in red while the microphone is muted in Windows" },
  'au.caps': { tr: "Caps Lock açıkken tuşunu beyaz yak", en: "Light Caps Lock in white while it is on" },
  'au.program': { tr: "Program", en: "Program" },
  'au.other': { tr: "Başka program", en: "Another program" },
  'au.exe': { tr: "Dosya adı, örneğin oyun.exe", en: "File name, for example game.exe" },
  'au.scene': { tr: "Sahne", en: "Scene" },
  'au.add': { tr: "Ekle", en: "Add" },
  'au.remove': { tr: "Kaldır", en: "Remove" },
  'au.missing': { tr: "{name} (silinmiş)", en: "{name} (deleted)" },
  'set.language': { tr: "Dil", en: "Language" },
  'set.layout': { tr: "Klavye düzeni", en: "Keyboard layout" },
  'set.layoutHint': { tr: "Efektler tuşların gerçek yerine göre hesaplanır.", en: "Effects follow where the keys really are." },
  'set.desk': { tr: "Görünüm", en: "Appearance" },
  'set.auto': { tr: "Windows gibi", en: "Like Windows" },
  'set.lightDesk': { tr: "Açık", en: "Light" },
  'set.darkDesk': { tr: "Koyu", en: "Dark" },
  'set.master': { tr: "Canlı ışığın genel parlaklığı", en: "Overall brightness of live light" },
  'set.dark': { tr: "Işığın sönmesi", en: "Light going off" },
  'set.darkScreen': { tr: "Ekran kapanınca ışığı söndür", en: "Turn the light off while the screen is off" },
  'set.darkLock': { tr: "Windows kilitliyken söndür", en: "Turn it off while Windows is locked" },
  'set.darkIdle': { tr: "Bilgisayara dokunulmayınca", en: "When nobody touches the PC" },
  'set.never': { tr: "Sönmesin", en: "Stay on" },
  'set.min': { tr: "{n} dakika sonra", en: "After {n} minutes" },
  'set.fine': { tr: "Kısık ışıkta ara tonlar (deneme)", en: "In-between levels in dim light (trial)" },
  'set.fineHint': { tr: "Yavaş geçişler daha yumuşak olur. Işık titrerse kapat.", en: "Slow changes get smoother. Switch it off if the light flickers." },
  'set.startup': { tr: "Başlangıç", en: "Startup" },
  'set.autostart': { tr: "Windows açılınca Prizma'yı tepside başlat", en: "Start Prizma in the tray when Windows starts" },
  'set.help': { tr: "Sorun mu var?", en: "Something wrong?" },
  'set.helpHint': { tr: "Tanı bilgisi Prizma ve Windows sürümünü, klavyenin USB kanallarını, ayarlarının okunup okunmadığını ve son hataları içerir. Kişisel bilgi içermez.", en: "The diagnostic text holds the Prizma and Windows versions, the keyboard's USB channels, whether its settings can be read, and recent errors. Nothing personal." },
  'set.copyDiag': { tr: "Tanı bilgisini kopyala", en: "Copy diagnostic text" },
  'set.copiedDiag': { tr: "Tanı bilgisi kopyalandı.", en: "Diagnostic text copied." },
  'set.report': { tr: "GitHub'da sorun bildir", en: "Report a problem on GitHub" },

  // errors coming from the app core (mapped from its fixed English messages)
  'err.notAccepted': { tr: 'klavye ayarı kabul etmedi (geri okumada efekt değişmemiş)', en: 'the keyboard did not accept the setting (unchanged when read back)' },
  'err.sceneEmpty': { tr: 'sahnenin bir adı olmalı', en: 'the scene needs a name' },
  'err.sceneLong': { tr: 'sahne adı en fazla 40 karakter olabilir', en: 'scene names can be at most 40 characters' },
  'err.sceneTaken': { tr: 'bu adla başka bir sahne var', en: 'another scene has this name' },
  'err.notFound': { tr: 'klavye bulunamadı', en: 'keyboard not found' },
  'err.noPerKey': { tr: 'bu klavye sürümünde tuş başına ışık kanalı yok; canlı efektler çalışmaz, klavyenin kendi efektleri yine de çalışabilir', en: 'this keyboard revision has no per-key lighting channel, so live effects cannot run; the built-in effects may still work' },
  'err.frame': { tr: 'Klavyeye kare gönderilemedi: {e}. Klavye yeniden bağlanınca canlı efekt kendiliğinden sürer.', en: 'Could not send a frame to the keyboard: {e}. The live effect carries on by itself once the keyboard is back.' },
} satisfies Record<string, L>;

export type Key = keyof typeof dict;

export function t(key: Key, vars?: Record<string, string | number>): string {
  let s: string = dict[key][i18n.lang];
  if (vars) for (const [k, v] of Object.entries(vars)) s = s.replaceAll(`{${k}}`, String(v));
  return s;
}

/** Messages from the Rust core are fixed English strings; show the known ones in the UI language. */
export function errText(e: unknown): string {
  const s = String(e);
  if (s.includes('did not accept')) return t('err.notAccepted');
  if (s.includes('scene name is empty')) return t('err.sceneEmpty');
  if (s.includes('scene name is longer')) return t('err.sceneLong');
  if (s.includes('another scene has this name')) return t('err.sceneTaken');
  if (/collection not found|K617 .* not found/i.test(s)) return t('err.notFound');
  if (s.includes('no per-key lighting channel')) return t('err.noPerKey');
  const frame = s.match(/^could not send a frame to the keyboard: (.*)$/);
  if (frame) return t('err.frame', { e: frame[1] });
  return s;
}
