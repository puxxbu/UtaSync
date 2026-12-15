# Technical Handover: Free & Open-Source Synced Lyrics Aggregator

## 1. Objective & Core Constraints

Dokumen ini adalah panduan teknis untuk pengembangan *tool/service* pengambil lirik tersinkron (`.lrc`) dengan fokus utama pada katalog **musik Jepang (J-Rock, J-Pop, Anime, Indie)** dan **band internasional**.

**Aturan Wajib (Strict Constraints):**
* **100% Gratis (Zero-Cost):** Tidak boleh menggunakan layanan berbayar, *paid API keys*, atau *freemium* yang membatasi kuota ketat.
* **Open-Source Ecosystem:** Seluruh *library*, dependensi, dan mekanisme *fallback* harus menggunakan proyek *open-source* (MIT, Apache 2.0, GPL, dll.).

Karena tidak ada satu database *open-source* tunggal yang mencakup 100% lagu Jepang/indie, arsitektur yang direkomendasikan adalah **Multi-Provider Waterfall Aggregator** dengan prioritas utama pada database *open-source*, diikuti *free community scrapers*, dan *local open-source AI fallback*.

## 2. Provider Catalog (Free & Open-Source Friendly)

### Tier 1: True Open-Source & Free Public API (Prioritas Utama)

#### A. LRCLIB
* **Lisensi & Biaya:** 100% Open-Source (MIT), gratis, tanpa API key, tanpa *rate-limit* ketat (selama wajar).
* **Kelebihan:** REST API resmi, sangat cepat, bersih, mendukung pencocokan berdasarkan durasi lagu, dan bahkan menyediakan *database dump* jika ingin *self-host*.
* **Kekurangan:** Katalog lagu Jepang *niche*/indie dan rilisan terbaru kadang belum tersedia.
* **Endpoint Utama:**
  * Exact match: `GET https://lrclib.net/api/get?artist_name={artist}&track_name={title}&album_name={album}&duration={seconds}`
  * Search: `GET https://lrclib.net/api/search?q={query}`
* **Header Wajib:** Sertakan `User-Agent` yang jelas (contoh: `MyLyricsTool/1.0 (https://github.com/user/repo)`).

### Tier 2: Free Public Endpoints via Open-Source Parsers (Untuk Cakupan Lagu Jepang)
*Catatan: Platform di bawah ini bukan open-source, namun dapat diakses gratis tanpa API key menggunakan parser/library open-source.*

#### B. NetEase Cloud Music / 163 Music
* **Kelebihan:** Database lagu Jepang (major hingga indie), anime, dan band global sangat masif. Mayoritas sudah tersinkron rapi.
* **Kekurangan:** Membutuhkan 2 langkah (*search* untuk mendapat `song_id`, lalu *fetch* lirik). Beberapa lagu menyertakan lirik terjemahan bahasa Mandarin (`tlyric`) yang perlu dipisahkan dari lirik asli (`lrc`).
* **Catatan Implementasi:** Ambil field `lrc.lyric` untuk lirik utama dan cocokkan durasi dalam milidetik.

#### C. PetitLyrics / プチリリ
* **Kelebihan:** Paling lengkap untuk lagu Jepang, termasuk band indie lokal dan dukungan *word-by-word sync*.
* **Kekurangan:** Response berbentuk XML dengan payload lirik yang di-encode (Base64 / format internal).
* **Catatan Implementasi:** Gunakan khusus sebagai *fallback* jika metadata mengandung karakter Jepang (Hiragana, Katakana, Kanji).

#### D. Kugou Music
* **Kelebihan:** Katalog Asia/Jepang kuat dan *timestamp* akurat.
* **Kekurangan:** Format default sering berupa `.krc` (kompresi zlib + XOR) yang harus didekode ke `.lrc` standar menggunakan *decoder* open-source.

*(Catatan: **Musixmatch** sengaja dikeluarkan dari prioritas utama karena sifatnya yang freemium, rate-limit ketat, dan butuh rotasi token tidak resmi. Hanya gunakan jika benar-benar dibutuhkan lewat library open-source).*

### Tier 3: 100% Local & Open-Source AI Fallback (Opsional untuk Lagu Langka)
Jika lagu band indie Jepang benar-benar tidak ditemukan di database manapun:
* **Whisper (`faster-whisper` / `stable-ts`):** Model *speech-to-text* open-source (MIT) yang berjalan lokal dan gratis. Dapat men-generate file `.lrc` tersinkron langsung dari file audio, termasuk dukungan bahasa Jepang yang sangat baik.

## 3. Recommended Fallback Waterfall Strategy

Agent harus mengimplementasikan strategi *waterfall* (berhenti begitu lirik tersinkron yang valid ditemukan) dengan memprioritaskan sumber *open-source*:

1. **Jalur Lagu Jepang / Asia** *(terdeteksi karakter Kana/Kanji atau tag genre J-Pop/J-Rock/Anime)*:
   `LRCLIB (Open-Source)` $\rightarrow$ `NetEase (163)` $\rightarrow$ `PetitLyrics` $\rightarrow$ `Kugou` $\rightarrow$ *(Opsional: Local Whisper)*

2. **Jalur Band Global / Umum**:
   `LRCLIB (Open-Source)` $\rightarrow$ `NetEase (163)` $\rightarrow$ *(Opsional: Local Whisper)*

## 4. Critical Engineering Challenges & Solutions

### A. Metadata Normalization (Khusus Musik Jepang)
Lagu Jepang sering gagal ditemukan karena perbedaan penulisan (Romaji vs Kanji/Kana) dan karakter *full-width*.
* **Unicode Normalization:** Selalu jalankan `NFKC` normalization pada judul dan nama artis (mengubah karakter *full-width* seperti `ＡＢＣ` atau spasi Jepang `　` menjadi standar ASCII).
* **Clean-up Regex:** Hapus *suffix* yang mengganggu pencarian seperti `(Remastered 2020)`, `(feat. ...)`, `- TV Size`, `[Official Video]`, dll., saat melakukan *fallback search*.
* **Dual Query:** Jika pencarian pertama gagal, coba hapus tanda baca atau cari hanya dengan `Artist + Title` tanpa nama album.

### B. Duration Matching (Wajib!)
Untuk menghindari ketidaksinkronan (misal: mendapat lirik versi *TV Size* padahal file audionya *Full Version*):
* Terapkan toleransi durasi $\pm 2$ **hingga** $3$ **detik** antara metadata lokal dan hasil dari provider.
* Jika selisih durasi $> 5$ detik, anggap tidak cocok dan lanjut ke kandidat/provider berikutnya.

### C. LRC Validation & Sanitization
Sebelum menyimpan hasil `.lrc`, pastikan:
* Memvalidasi keberadaan pola *timestamp* standar: `\[\d{2}:\d{2}\.\d{2,3}\]`.
* Membuang hasil jika hanya berisi *plain lyrics* (tanpa timestamp) kecuali user mengizinkan *fallback* ke *plain text*.
* Membersihkan baris *credit* otomatis yang sering muncul di NetEase/Kugou (contoh: baris awal bertuliskan `作词 : ...` atau `作曲 : ...`).

## 5. Reference Open-Source Repositories & Libraries

Agent **wajib** merujuk atau menggunakan *library* open-source berikut agar tidak perlu membuat *parser* dari nol:
* **`syncedlyrics` (Python - MIT License):** Referensi dan *library* terbaik untuk arsitektur *multi-provider* gratis (LRCLIB, NetEase, Megalobiz, dll.).
* **`163MusicLyrics` (C# - GPL/MIT):** Referensi lengkap untuk *fetching* dan *parsing* API NetEase & Kugou.
* **`stable-ts` / `faster-whisper` (Python - MIT License):** Untuk *fallback* generate `.lrc` lokal berbasis AI tanpa biaya API.
* **`OpenLyrics` / `ESLyric` (C++/JS - Open-Source):** Referensi *source script* untuk berbagai provider lirik gratis.

## 6. Implementation Checklist for Dev Agent

* [ ] Pastikan seluruh dependensi yang diinstal berlisensi *open-source* dan tidak memerlukan *paid API key*.
* [ ] Buat *interface/base class* `LyricsProvider` dengan method standar `search(title, artist, album, duration) -> Optional[LrcResult]`.
* [ ] Implementasikan `LRCLIBProvider` terlebih dahulu sebagai *primary open-source baseline*.
* [ ] Implementasikan `NetEaseProvider` dengan *duration matching* dan *parser* `lrc.lyric`.
* [ ] Buat modul `MetadataNormalizer` (Unicode NFKC, regex cleaner, deteksi karakter Jepang).
* [ ] Implementasikan *rate-limiter*, *timeout* (5–10 detik per provider), dan *local caching* (SQLite/JSON) agar hemat *request*.
* [ ] Tambahkan *unit test* menggunakan sampel lagu Jepang (Kanji/Romaji) dan band Barat.