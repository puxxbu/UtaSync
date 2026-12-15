# Rencana pengembangan Media Presence

Media Presence menampilkan lagu yang sedang diputar dan mengikuti liriknya dalam satu jendela kecil. Untuk lagu Jepang, tulisan asli tetap utuh dan tebal di dalam kartu lirik gelap, furigana hiragana berada tepat di atas token yang mengandung kanji, dan baris romaji tampil rapi di bawah tulisan asli. Rancangan jendelanya ada di [DESIGN.md](DESIGN.md).

## Target versi pertama

- Windows 11 x64 sebagai target awal. Uji dengan Spotify Desktop, YouTube di Edge dan Chrome, serta satu pemutar lokal yang melaporkan sesi media Windows.
- Deteksi sesi otomatis dan sediakan pemilih sumber saat pengguna ingin mengikuti sesi tertentu. Tampilkan judul, artis, sumber, posisi, dan durasi jika tersedia. Judul album, artis album, subtitle, artwork, genre, nomor track, jumlah track album, dan jenis media dapat disimpan sebagai metadata opsional dan dilihat dari menu **Detail sumber**.
- Ambil lirik dari LRCLIB dan dukung impor `.lrc` lokal untuk versi lagu yang sulit dicocokkan. Siapkan NetEase Cloud Music, QQ Music, dan UtaTen sebagai sumber tambahan sesuai urutan dan status akses di bagian [Penyedia lirik](#penyedia-lirik). Saat posisi dan timestamp tersedia, sinkronkan per baris dan sediakan koreksi offset.
- Tampilkan tulisan asli Jepang (kanji, hiragana, dan katakana), hiragana, serta romaji. Lagu dengan teks bahasa lain tetap dapat ditampilkan dalam tulisan aslinya.
- Sediakan **Selalu di atas** supaya jendela bisa dipakai di samping atau di atas pemutar. Pengaturan ringkas menangani ukuran lirik, lapisan bacaan, offset, dan pencarian lirik online. Mode caption transparan, terjemahan, dan integrasi per situs masuk tahap lanjutan.

Windows GSMTC memberi akses ke sesi yang dipublikasikan oleh aplikasi. Cakupan yang realistis adalah semua sesi yang Windows tampilkan, dengan isi metadata sesuai yang dikirim setiap sumber. Browser bisa memberi label sumber berupa nama browser saja. URL, ID video, tab asal, metadata yang kosong, dan posisi yang akurat harus diperlakukan sebagai batas integrasi dan dicatat saat pengujian. [Microsoft GSMTC](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager) · [Properti sesi media](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmediaproperties) · [Media Session API](https://developer.mozilla.org/en-US/docs/Web/API/Media_Session_API)

## Stack dan alur data

| Bagian | Pilihan awal |
|---|---|
| Desktop dan tampilan | GPUI resmi dari Zed Industries. Mulai dengan `gpui` dan `gpui_platform` versi `0.3.0`. Backend Windows memakai Win32, Direct3D 11, dan DirectWrite. Gunakan elemen GPUI untuk jendela, popover, dan anotasi lirik. |
| Media | Crate `windows` dengan fitur `Media_Control` sebagai titik masuk. Rust membaca sesi, menangani event, dan menyimpan snapshot aktif. |
| Data lirik | LRCLIB API v1 sebagai sumber awal, dengan adaptor terpisah untuk penyedia tambahan. Seluruh hasil masuk ke model lirik Rust yang sama. Impor LRC, cache terbatas, preferensi, dan offset disimpan di direktori data aplikasi. |
| Bacaan Jepang | Lindera dengan kamus Jepang sebagai kandidat tokenizer, lalu `wana_kana` untuk konversi kana dan romanisasi. Validasi akurasi dan ukuran kamus sebelum memilih varian distribusinya. |

[GPUI untuk Windows](https://gpui.rs/docs/platforms/windows/) · [Versi GPUI](https://gpui.rs/docs/reference/versioning/) · [Windows bindings](https://github.com/microsoft/windows-rs) · [LRCLIB](https://lrclib.net/docs) · [Lindera](https://github.com/lindera/lindera) · [WanaKana Rust](https://docs.rs/wana_kana/latest/wana_kana/)

```text
Sesi Windows → snapshot sesi dan pemilihan sumber → identitas lagu
Posisi media + waktu pembaruan → jam playback Rust ───────────────┐
Identitas lagu → LRC lokal/cache/penyedia aktif → anotasi Jepang ─┤
                                        snapshot tampilan → UI ←─┘
```

- `MediaSnapshot` menyimpan identitas sesi runtime, aplikasi sumber, metadata opsional, status putar, dan timeline. Bedakan nilai kosong dari posisi `0:00` yang benar. Identitas sesi berbeda dari identitas lagu karena satu pemutar bisa berganti track dan beberapa sesi bisa berasal dari aplikasi yang sama.
- Setiap perpindahan sesi atau track menghasilkan revisi baru, menghapus lirik sebelumnya dari layar, dan mencocokkan respons lirik dengan revisi yang memintanya. Pisahkan cache lagu dari referensi sesi runtime. Data UI terdiri dari snapshot awal dan pembaruan terurut agar jendela dapat kembali sinkron setelah dibuka atau dipulihkan.
- `LyricDocument` menyimpan jenis hasil, sumber lirik, ID versi jika tersedia, dan daftar baris. Setiap baris menyimpan teks asli, timestamp opsional, dan anotasi yang memakai rentang teks asli. Timer memilih indeks baris. Token dipakai untuk keterbacaan dengan UI yang menyorot per baris.

## Langkah pengembangan

### 1. Buktikan cakupan sesi di Windows

1. Siapkan Rust MSVC, Microsoft C++ Build Tools, dan Windows SDK. Buat contoh CLI Rust kecil pada fase implementasi untuk memanggil `RequestAsync`, `GetSessions`, dan `GetCurrentSession`.
2. Ambil `TryGetMediaPropertiesAsync`, `GetPlaybackInfo`, `GetTimelineProperties`, dan `SourceAppUserModelId` dari tiap sesi. Catat kolom yang benar-benar terisi, selisih posisi, dan perubahan selama play, pause, seek, pergantian lagu, serta saat pemutar ditutup.
3. Ulangi saat Spotify dan YouTube berjalan bersamaan, serta untuk video YouTube biasa dan musik atau video live. Simpan hasil per sumber agar cakupan produk mengikuti hasil nyata. [Prasyarat GPUI](https://gpui.rs/docs/platforms/windows/) · [API sesi Windows](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssession)

**Selesai ketika** metadata dan perilaku posisi untuk setiap sumber uji sudah tercatat, dan sumber dengan timeline yang kurang lengkap bisa dibedakan dari sesi yang tidak muncul.

### 2. Buat shell desktop dan pemilihan sumber

1. Inisialisasi aplikasi Cargo dengan `gpui` dan `gpui_platform`. Mulai dari Quick Start resmi untuk membuka jendela Windows dengan `gpui_platform::application()`. Buat percobaan UI dengan teks Jepang statis, satu popover, dan tombol **Selalu di atas**. Uji pin dan unpin di atas browser berjendela, title bar Windows, serta pemenggalan anotasi pada lebar `420 px` dan skala `100–200%` sebelum membangun UI lengkap. [Quick Start GPUI](https://gpui.rs/get-started/) · [Pengaturan title bar GPUI](https://docs.rs/gpui/0.3.0/gpui/struct.TitlebarOptions.html)
2. Pisahkan layanan Rust `media`, `lyrics`, `japanese`, dan `sync` dari view GPUI. Hubungkan layanan media ke event `SessionsChanged`, `CurrentSessionChanged`, dan event metadata, playback, serta timeline pada sesi yang diamati. Lepas handler ketika sesi hilang. Pakai pembacaan ulang berinterval rendah jika data event pada sumber tertentu terbukti terlambat. Jalankan I/O dan tokenisasi di luar thread UI, lalu terapkan snapshot terbaru pada entity GPUI di thread UI. [Konteks GPUI](https://gpui.rs/docs/concepts/contexts/)
3. Dalam mode **Otomatis**, pilih sesi utama Windows jika sedang diputar. Berikutnya pilih sesi yang masih bermain dengan mempertahankan sumber aktif bila layak, lalu gunakan sesi utama Windows atau sesi aktif terakhir yang masih tersedia ketika semua dijeda. Pilihan manual bertahan selama sesinya ada, lalu kembali ke **Otomatis** jika sesi ditutup.
4. Render judul, artis, thumbnail jika ada, dan pemilih sumber. Uji dulu dengan fixture lokal untuk sesi kosong, metadata parsial, satu sesi, dan beberapa sesi yang namanya sama.

Contoh perintah untuk tahap implementasi dari root repo. Setelah menambahkan dependensi, gunakan contoh Quick Start sebagai isi `src/main.rs`, lalu jalankan `cargo run`. Simpan `Cargo.lock` dan naikkan versi kedua crate GPUI bersama-sama. [Instalasi GPUI](https://gpui.rs/docs/installation/) · [Versi GPUI](https://gpui.rs/docs/reference/versioning/)

```powershell
cargo init --bin --name media-presence --vcs none .
cargo add gpui@=0.3.0 gpui_platform@=0.3.0
# Tambahkan kode Quick Start GPUI ke src/main.rs.
cargo run
```

**Selesai ketika** percobaan jendela lolos uji pin, DPI, dan teks Jepang, lalu jendela menunjukkan media aktif dengan benar dan sepasang sesi bisa dipilih tanpa UI berpindah sendiri dari pilihan manual.

### 3. Cari dan baca lirik

1. Prioritaskan `.lrc` yang diimpor untuk track saat ini, lalu hasil cache lokal. Gunakan `GET /api/get` dengan judul dan artis jika keduanya tersedia. Sertakan album dan durasi dalam detik jika tersedia dan valid.
2. Pakai `GET /api/search` jika pencocokan langsung gagal atau data sumber kurang lengkap. Pertahankan judul asli dan gunakan variasi query yang terbatas untuk judul video. Cocokkan judul, artis, dan durasi. Untuk hasil ambigu, tampilkan beberapa pilihan versi atau impor LRC; hindari memilih otomatis jika identitas lagunya lemah.
3. Tangani hasil lirik sinkron, teks saja, instrumental, tidak ditemukan, dan kegagalan jaringan. Parser menangani UTF-8/BOM, CRLF, timestamp berulang pada satu baris, pecahan detik, urutan campur, dan `[offset:]`. Pertahankan urutan file untuk baris yang punya timestamp sama.
4. Jalankan pencarian secara berurutan pada penyedia aktif. Kirim hanya metadata lagu yang dibutuhkan tiap layanan dan gunakan timeout serta cache per penyedia. Hormati `Retry-After` dan identifikasi klien LRCLIB dengan `User-Agent` aplikasi. Sediakan pilihan mematikan lookup online. Impor lokal tetap bisa digunakan tanpa jaringan. [Dokumentasi API LRCLIB](https://lrclib.net/docs)

**Selesai ketika** lagu uji bisa menemukan lirik yang benar, versi ganda bisa dipilih pengguna, dan file lokal tetap tampil ketika koneksi gagal.

#### Penyedia lirik

Urutan awal mengikuti daftar pada screenshot. File `.lrc` pilihan pengguna dan cache versi yang sudah dipilih diperiksa sebelum pencarian online. Sumber lirik dipilih berdasarkan identitas lagu, sehingga lagu yang diputar di Spotify atau YouTube bisa mendapat lirik dari penyedia mana pun yang aktif.

| Prioritas online | Penyedia | Format dan peran |
|---|---|---|
| 1 | LRCLIB | Katalog open-source (MIT) gratis, exact match + search dengan toleransi durasi. [Dokumentasi LRCLIB](https://lrclib.net/docs) |
| 2 | NetEase Cloud Music (163) | Fallback utama untuk lagu Jepang (major hingga indie), anime, dan global dengan duration matching dan sanitasi baris credit `作词`/`作曲`. |
| 3 | PetitLyrics (プチリリ) | Fallback khusus lagu Jepang/Asia (`wsy` XML tersinkron jika tersedia + teks Jepang untuk mode baca). |
| 4 | Kugou Music | Fallback katalog Asia/Jepang dan global dengan format `.lrc` UTF-8 Base64 tersinkron serta toleransi durasi. |

Aktifkan adaptor tambahan setelah akses dan hasilnya terverifikasi. Di antara penyedia aktif, berhenti saat menemukan lirik bertimestamp dengan kecocokan yang kuat. Simpan hasil teks yang cocok sebagai cadangan bila pencarian berikutnya tidak menemukan lirik sinkron. Untuk cover, live, atau versi dengan durasi berbeda, minta pengguna memilih versi bila kecocokannya ambigu. Simpan asal hasil untuk membedakan versi dan offset antarpenyedia.

### 4. Sinkronkan lirik dengan playback

1. Buat anchor dari posisi media dan `LastUpdatedTime`, lalu gunakan clock monotonic untuk progres lokal. Hitung progres berdasarkan status `Playing` dan playback rate yang kredibel, dengan asumsi `1×` jika sumber tidak memberikannya. Jika timestamp sumber tidak layak dipakai, gunakan waktu snapshot lokal dan verifikasi kualitas progres per sumber.
2. Perbarui anchor saat seek, play/pause, perubahan rate, perpindahan sumber, atau perubahan track. Bekukan progres ketika pause. Bandingkan dengan snapshot baru secara berkala untuk mengoreksi drift. Jika sumber benar-benar tidak menyediakan timeline, tampilkan lirik dalam mode baca.
3. Cari baris aktif dari timestamp efektif (`timestamp LRC − offset bawaan − koreksi pengguna`, minimum `0`). Nilai positif memajukan kemunculan lirik. Simpan koreksi per identitas versi lagu dan pilih baris terakhir yang sudah mencapai waktu mulai. Baris bertimestamp identik dapat ditampilkan sebagai satu kelompok. Sebelum timestamp pertama, tampilkan baris pertama sebagai berikutnya. [Format timestamp dan offset LRC](https://subtitld.org/formats/lrc)
4. Kirim perubahan indeks atau status dari backend ke UI, dan batasi pembaruan penunjuk waktu. Saat jendela dipulihkan, minta snapshot terbaru. [Timeline GSMTC](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessiontimelineproperties)

**Selesai ketika** pause membekukan lirik, seek maju dan mundur memilih baris yang tepat, dan hasil pencarian lagu lama tidak pernah menggantikan lagu aktif.

### 5. Tambahkan bacaan Jepang

1. Tokenisasi baris Jepang dengan kamus berfitur bacaan. Simpan tulisan asli dan rentang tiap kelompok kata, termasuk okurigana serta tanda baca.
2. Bentuk bacaan hiragana dari hasil kamus dan romaji dengan gaya Hepburn yang konsisten. Validasi partikel berdasarkan konteks, misalnya `を` → `o`, `は` sebagai partikel → `wa`, dan `へ` sebagai partikel → `e`. Pertahankan kata Latin yang sudah ada. Prioritaskan bacaan yang disediakan secara manual bila tersedia.
3. Untuk token tak dikenal atau kanji dengan bacaan yang meragukan, biarkan tulisan asli tampil dan kosongkan anotasi token jika kamus tidak punya kandidat yang masuk akal. Bacaan otomatis bisa berbeda dari pelafalan penyanyi. Jalankan anotasi saat dokumen berubah dan gunakan kembali hasilnya selama playback.
4. Render setiap kelompok sebagai kolom vertikal di GPUI dengan furigana hiragana kecil tepat di atas token yang mengandung kanji (disembunyikan pada token kana/Latin murni agar aliran teks rapat dan sejajar di baseline bawah). Susun kelompok dalam baris yang membungkus antarkelompok, lalu tampilkan romaji sebagai satu baris utuh rata tengah di bawah tulisan asli. Uji pemenggalan kata saat resize, fallback font Jepang, teks campuran Latin, dan lirik Jepang yang hanya berisi kanji. Gunakan bahasa sumber jika tersedia dan hindari menetapkan bahasa Jepang hanya dari keberadaan kanji. [Lindera](https://github.com/lindera/lindera) · [WanaKana Rust](https://docs.rs/wana_kana/latest/wana_kana/) · [Contoh layout teks GPUI](https://gpui.rs/docs/examples/#layout-and-text)

**Selesai ketika** `あんたは酔っ払うと` menampilkan `よっぱらう` tepat di atas `酔っ払う` dan `anta wa yopparau to` di bawahnya, serta tulisan asli tetap utuh pada baris dengan bacaan yang belum lengkap.

### 6. Poles dan uji paket Windows

1. Terapkan ukuran jendela, hierarki lirik, fokus keyboard, tema sistem, dan status di [DESIGN.md](DESIGN.md). Untuk **Selalu di atas**, ambil `HWND` dari `HasWindowHandle` dan ubah z-order melalui adaptor kecil Win32 memakai `SetWindowPos` dengan `HWND_TOPMOST` atau `HWND_NOTOPMOST`. Pertahankan ukuran, posisi, dan fokus jendela. Simpan pilihan tampilan dan pulihkan posisi jendela di area monitor yang masih tersedia. [Handle jendela GPUI](https://docs.rs/gpui/latest/gpui/struct.Window.html#impl-HasWindowHandle-for-Window) · [Win32 SetWindowPos](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setwindowpos)
2. Jalankan matriks uji di bawah pada build rilis. Catat kemampuan nyata per player dan browser, terutama apakah sumber menyediakan artis, durasi, posisi, artwork, dan event seek.
3. Bangun executable dengan `cargo build --release --locked`. Toolchain Windows SDK harus menyediakan `fxc.exe` untuk build shader rilis GPUI. Uji executable dan asetnya terlebih dahulu, lalu buat installer x64 dengan NSIS. Uji di Windows 11 x64 tanpa toolchain development, termasuk kebutuhan runtime, kompatibilitas Direct3D 11, font Jepang, aset kamus, peluncuran pertama tanpa sesi, dan pemulihan setelah sesi ditutup. [Build GPUI untuk Windows](https://gpui.rs/docs/platforms/windows/) · [NSIS](https://nsis.sourceforge.io/Main_Page)

**Selesai ketika** pengguna dapat memasang aplikasi, memutar media, melihat lirik bergerak, beralih sumber, dan membaca atau mengimpor lirik saat data online tidak tersedia.

## Matriks uji MVP

| Skenario | Hasil yang diharapkan |
|---|---|
| Spotify Desktop dan YouTube di Edge/Chrome | Judul tampil untuk sesi yang dipublikasikan. Data kosong tersaji dengan benar dan sumber ditulis sesuai identitas yang dapat diverifikasi. |
| Pemutar lokal dan dua sumber aktif | Auto stabil, sumber bisa dipilih manual, dan pilihan yang ditutup kembali ke Auto. |
| Pause, resume, seek, rate berbeda, lagu berubah cepat | Posisi dan baris aktif mengikuti perubahan. Untuk sumber dengan timeline yang layak, target awal adalah baris yang benar maksimal 500 ms setelah playback melewati timestamp, di luar variasi timing file lirik. |
| Cover, live, judul ambigu, durasi berbeda | Pengguna bisa memilih versi, mengimpor LRC, atau membaca teks tanpa sinkron ketika posisi tidak tersedia. |
| Offline, `429`, instrumental, lirik teks saja | Masing-masing punya perilaku yang berbeda. Impor lokal tetap berfungsi dan retry mengikuti respons provider. |
| Fallback antarpenyedia aktif | Hasil kosong atau teks biasa dari penyedia awal masih memberi kesempatan ke penyedia berikutnya. Versi yang cocok memakai timing miliknya sendiri. Jika hanya ada teks yang cocok, aplikasi masuk mode baca. |
| Lirik panjang, font Jepang, 100–200% scaling, tema, keyboard | Romaji tetap terkait dengan kata, tulisan asli dapat dibaca, fokus terlihat, dan jendela bisa dipakai pada ukuran minimum. |

## Setelah MVP

- Mode caption transparan dan opsional click-through, sesudah semat jendela serta perilaku multi-monitor tervalidasi.
- Terjemahan Bahasa Indonesia atau Inggris sebagai lapisan opsional bila ada sumber terjemahan. Sinkron kata atau suku kata dapat ditambahkan bila sumber punya timing yang sesuai.
- Integrasi browser opsional jika hasil uji menunjukkan celah penting pada identitas tab, judul YouTube, atau timeline. Dukungan OS lain memakai adaptor media masing-masing jika dibutuhkan.
- Daftar belajar kanji dan kosakata dimulai dengan penyimpanan lokal. [Rencana daftar belajar dan Yomitan](#rencana-daftar-belajar-dan-yomitan)

## Rencana daftar belajar dan Yomitan

Pengguna menyimpan kata atau satu kanji yang mereka temukan saat mendengarkan lagu, lalu membukanya kembali untuk belajar. Tahap 1 dan 2 membentuk versi lokal yang bisa dipakai dengan browser tertutup. Tahap 3 menghubungkan daftar tersebut ke Yomitan lewat clipboard. Tahap 4 opsional jika pengguna ingin melihat definisi langsung di Media Presence.

### 1. Simpan pilihan dari lirik secara lokal

1. Tambahkan menu **Save for study** pada token Jepang di area lirik GPUI. Untuk kata berkanji, pengguna dapat menyimpan kata utuh atau memilih satu kanji dari kata tersebut. Gunakan token asli untuk aksi simpan agar hasilnya konsisten di mode romaji per kata dan per suku kata. Sediakan akses lewat menu keyboard.
2. Saat menu dibuka, ambil salinan token, baris lirik, dan metadata lagu agar pergantian baris atau lagu tidak mengubah pilihan yang akan disimpan. Simpan tulisan asli, jenis entri, bacaan jika tersedia, judul dan artis, cuplikan baris lirik, timestamp baris jika tersedia, serta tanggal simpan. Untuk satu kanji, tampilkan bacaan kata asal sebagai konteks agar pengguna bisa membedakannya dari bacaan kanji yang berdiri sendiri.
3. Simpan daftar ke berkas JSON tersendiri di direktori data Media Presence. Gunakan pola tulis atomik dari penyimpanan pengaturan. Penyimpanan ulang entri yang sama menambah konteks lagu jika berbeda. Untuk kata, gunakan tulisan dan bacaan yang tersedia sebagai dasar pencocokan agar kata dengan bacaan berbeda bisa tetap terpisah. Beri umpan balik **Saved** atau pesan kegagalan tulis.

**Selesai ketika** pengguna dapat menyimpan kata atau kanji tanpa koneksi, berpindah lagu saat menu terbuka, lalu membuka ulang app dan tetap mendapatkan entri beserta konteks yang benar.

### 2. Tampilkan daftar belajar di Media Presence

1. Tambahkan **Study list** di menu pengaturan. Tampilkan simpanan terbaru, pencarian berdasarkan tulisan atau bacaan, dan filter **Words** serta **Kanji**. Di detail entri, tampilkan baris lirik, lagu, artis, timestamp, dan catatan pribadi yang bisa diedit.
2. Sediakan **Copy term**, **Copy line**, dan penghapusan entri. Tambahkan ekspor TSV UTF-8 untuk entri yang dipilih agar pengguna bisa membawa tulisan, bacaan, catatan, dan konteks lagu ke Anki. [Impor teks di Anki](https://docs.ankiweb.net/importing/text-files.html)

**Selesai ketika** pengguna dapat menemukan, membuka, mengedit catatan, dan menyalin simpanan secara offline. Pastikan aksara Jepang serta catatan multibaris tetap terbaca pada hasil ekspor.

### 3. Tambahkan lookup Yomitan dan kartu Anki

1. Tambahkan **Look up in Yomitan** pada entri tersimpan untuk menyalin tulisan yang dipilih. Pengguna dengan pemantauan clipboard Yomitan aktif akan mendapat hasil pencarian di browser yang sedang berjalan. Sediakan petunjuk singkat untuk membuka halaman Search Yomitan dan menempel teks secara manual. [Dukungan clipboard Yomitan](https://yomitan.wiki/privacy/)
2. Pengguna memilih definisi dan membuat kartu kosakata atau kanji melalui integrasi Yomitan dan AnkiConnect. Tambahkan **Copy terms** untuk menyalin satu entri per baris bagi pengguna fitur batch Yomitan yang masih eksperimental. Untuk kartu yang perlu membawa konteks lagu, sediakan pilihan **Copy line** atau ekspor TSV dari tahap 2. [Yomitan dan Anki](https://yomitan.wiki/anki/)

**Selesai ketika** satu kata dan satu kanji dari daftar lokal berhasil dicari di Yomitan dan dijadikan kartu Anki. Uji juga saat ekstensi, pemantauan clipboard, atau Anki belum aktif agar aksi di Media Presence tetap jelas.

### 4. Evaluasi definisi langsung di jendela GPUI

Uji endpoint lokal `/termEntries` dan `/kanjiEntries` dengan kamus yang terpasang di Yomitan. Jika alurnya layak dipakai, tampilkan definisi di detail entri setelah pengguna meminta pencarian. Jalur ini memerlukan komponen tambahan serta pengaktifan Yomitan API. Daftar lokal tetap dapat dibuka saat API atau browser sedang tidak berjalan. [Yomitan API](https://github.com/yomidevs/yomitan-api#api-paths)
