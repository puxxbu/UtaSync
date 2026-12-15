---
name: Media Presence
description: Utilitas desktop Windows untuk menampilkan lirik tersinkron dengan atmosfer gelap ala Spotify, kartu lirik bertingkat (furigana di atas kanji, lirik asli tebal, romaji di bawah), dan kontrol berbentuk pill.
colors:
  brand:
    accent: "#1ED760"
    accentBorder: "#1DB954"
    background: "#121212"
    surface: "#181818"
    interactive: "#1F1F1F"
  text:
    primary: "#FFFFFF"
    secondary: "#B3B3B3"
    nearWhite: "#CBCBCB"
    emphasis: "#FDFDFD"
  lyricCard:
    wine: "#3B1720"
    dark: "#1E1E1E"
    midnight: "#17223B"
    furigana: "#E0869A"
    romaji: "#B3B3B3"
    defaultOpacity: 0.92
  window:
    defaultOpacity: 0.88
    minOpacity: 0.00
    maxOpacity: 1.00
  surface:
    cardDark: "#252525"
    cardMid: "#272727"
    borderGray: "#4D4D4D"
    borderLight: "#7C7C7C"
    divider: "#282828"
  semantic:
    negative: "#F3727F"
    warning: "#FFA42B"
    announcement: "#539DF5"
typography:
  ui:
    fontFamily: "Segoe UI Variable, Segoe UI, Hiragino Sans, Yu Gothic UI, Meiryo, MS Gothic"
    baseSize: 14px
    smallSize: 12px
  lyric-furigana:
    fontFamily: "Yu Gothic UI, Meiryo, MS Gothic"
    fontSize: 12px
    fontWeight: 500
    lineHeight: 1.25
  lyric-original:
    fontFamily: "Yu Gothic UI, Meiryo, MS Gothic, Segoe UI Variable"
    fontSize: 28px
    fontWeight: 700
    lineHeight: 1.35
  lyric-romaji:
    fontFamily: "Segoe UI Variable, Segoe UI"
    fontSize: 14px
    fontWeight: 400
    lineHeight: 1.4
rounded:
  card: 8px
  lyricCard: 12px
  pillLarge: 500px
  pillFull: 9999px
  circle: 50%
spacing:
  base: 8px
  compact: 4px
  controlGap: 8px
  inset: 20px
---

# Media Presence — Design System

Sistem desain **Media Presence** mengadaptasi prinsip visual [Spotify DESIGN.md](https://getdesign.md/spotify/design-md) ke dalam utilitas desktop Windows 11 berbasis GPUI.

## 1. Visual Theme & Atmosphere

Media Presence adalah pemutar pendamping berlatar gelap pekat (`#121212`, `#181818`, `#1F1F1F`) dengan filosofi **"content-first darkness"** — antarmuka surut ke bayangan agar teks lirik dan warna kartu menjadi fokus utama. Setiap permukaan memakai gradasi arang netral, sementara warna aksen fungsional hanya datang dari **Spotify Green (`#1ED760`)** untuk indikator aktif serta progres playback, dan **kartu lirik bernuansa gelap hangat (`#3B1720`)** yang membingkai lirik aktif agar nyaman dibaca sekilas.

Geometri antarmuka mengandalkan bentuk **pill dan lingkaran**: tombol aksi memakai radius pill penuh (`9999px`), tombol ikon memakai lingkaran (`50%`), dan panel menu memakai sudut `8px` dengan bayangan gelap yang tegas.

**Karakteristik Utama:**
- Tema gelap imersif nyaris hitam (`#121212`–`#1F1F1F`) — UI menghilang di belakang lirik.
- **Spotify Green (`#1ED760`)** khusus untuk kontrol aktif, pin aktif, status tersinkron, dan bilah progres — tidak dipakai sebagai dekorasi acak.
- **Kartu Lirik Terpusat (`#3B1720`)** beradius `12px` dengan hirarki tiga lapis: furigana lembut di atas kanji, teks asli putih tebal di tengah, dan satu baris romaji rapi di bawah.
- Geometri tombol **pill (`9999px`)** dan ikon **lingkaran (`50%`)** yang ringkas dan taktil.
- Tipografi padat bergaya aplikasi (`12px–16px` untuk UI, `28px` tebal untuk baris lirik aktif).
- Warna semantik: merah error (`#F3727F`), oranye peringatan (`#FFA42B`), biru info (`#539DF5`).

## 2. Color Palette & Roles

### Primary Brand & Surfaces
- **Near Black (`#121212`)**: Latar dasar jendela utama (`Level 0`).
- **Dark Surface (`#181818`)**: Header metadata, footer status, dan kontainer mode baca (`Level 1`).
- **Mid Dark (`#1F1F1F`)**: Latar tombol pill, kontrol pengaturan, dan permukaan interaktif.
- **Spotify Green (`#1ED760`)**: Aksen fungsional utama — bilah progres lagu, indikator **Semat** aktif, checkbox/status aktif.
- **Spotify Green Border (`#1DB954`)**: Varian garis tepi aksen hijau.

### Lyric Stage Card (Content Accent)
- **Warm Dark Card (`#3B1720`)**: Permukaan kartu lirik aktif agar lirik menonjol kontras di atas latar `#121212`.
- **Card Subtle Border (`#542430`)**: Garis tepi tipis opsional pada kartu lirik.
- **Furigana Rose (`#E0869A`)**: Warna bacaan hiragana (furigana) di atas token yang mengandung kanji.

### Text
- **White (`#FFFFFF`)**: Teks primer, baris lirik aktif, judul lagu, label tombol aktif.
- **Silver (`#B3B3B3`)**: Teks sekunder, nama artis, status footer, baris romaji, pratinjau baris berikutnya.
- **Near White (`#CBCBCB`)**: Teks sekunder dengan kontras sedikit lebih tinggi (daftar sesi / mode baca).
- **Light (`#FDFDFD`)**: Penekanan maksimal.

### Surface, Border & Semantic
- **Dark Card (`#252525`)**: Popover menu sumber dan panel pengaturan (`Level 2`).
- **Mid Card (`#272727`)**: Permukaan hover pada tombol dan item menu.
- **Border Gray (`#4D4D4D`)**: Garis tepi kontrol gelap atau tombol non-solid.
- **Light Border (`#7C7C7C`)**: Garis tepi tombol outlined dan fokus keyboard.
- **Divider (`#282828`)**: Pemisah tipis `1px` antara header, area lirik, dan footer.
- **Negative Red (`#F3727F`)**: Pesan gagal memuat lirik atau akses media Windows gagal.
- **Warning Orange (`#FFA42B`)**: Peringatan offset / pencarian online nonaktif.
- **Announcement Blue (`#539DF5`)**: Status pencarian berlangsung atau informasi versi.

### Shadows
- **Heavy (`rgba(0, 0, 0, 0.5) 0px 8px 24px`)**: Popover daftar sumber dan panel pengaturan.
- **Medium (`rgba(0, 0, 0, 0.3) 0px 8px 8px`)**: Kartu lirik dan permukaan terangkat.

## 3. Typography Rules

### Font Families
- **UI & Romaji**: `Segoe UI Variable`, fallback `Segoe UI`, `Helvetica Neue`, `Arial`
- **Teks Jepang & CJK**: `Yu Gothic UI`, fallback `Meiryo`, `MS Gothic`, `Hiragino Sans`
- **Waktu Playback**: Angka tabular (`tabular-nums`) agar posisi dan durasi tidak bergeser tiap detik.

### Hierarchy

| Role | Size | Weight | Color | Notes |
|---|---|---|---|---|
| Lyric Original (Active) | `28px` (default `20–44px`) | `700` (Bold) | `#FFFFFF` | Baris asli Jepang/non-Jepang, fokus utama |
| Lyric Furigana | `12px` | `500`–`600` | `#E0869A` | Hanya di atas token berkanji |
| Lyric Romaji | `14px` | `400`–`500` | `#B3B3B3` | Satu baris utuh rata tengah di bawah lirik asli |
| Lyric Next Preview | `14px` | `400` | `#B3B3B3` | Pratinjau satu baris berikutnya di luar kartu |
| Track Title | `16px` | `700` | `#FFFFFF` | Elipsis bila terlalu panjang |
| Artist / Metadata | `13px`–`14px` | `400` | `#B3B3B3` | Subjudul media dan daftar sumber |
| Pill Button Label | `12px` | `700` | `#FFFFFF` / `#000000` | Kompak, huruf kapital atau label pendek tegas |
| Status & Time | `12px` | `400`–`600` | `#B3B3B3` | Footer status dan `posisi / durasi` |

### Prinsip Lirik Tiga Lapis (Per-Token & Zero-Delay)
1. **Furigana di atas kanji saja**: Hanya token yang mengandung kanji (mis. `酔っ払う` → `よっぱらう` atau `よ っ ぱ ら う` pada mode suku kata) yang menampilkan furigana di atasnya. Token hiragana/katakana/Latin murni tidak diberi furigana duplikat, dengan semua karakter utama sejajar di baseline yang sama.
2. **Teks asli tebal & utuh**: Kanji, katakana, hiragana, kata Latin, dan tanda baca dipertahankan pada satu garis dasar yang stabil dan membungkus antarkelompok token saat jendela dipersempit.
3. **Ejaan romaji terpisah per unit di bawah tiap token**: Setiap kanji, katakana, maupun hiragana memiliki romaji sendiri tepat di bawah tokennya (bukan digabung menjadi satu kalimat romaji datar), dengan dua mode yang dapat dipilih di menu **Atur**:
   - **Per kata** (`Word`): mis. `あんた` (`anta`), `は` (`wa`), `酔っ払う` (`yopparau`), `と` (`to`), `メロディ` (`merodi`).
   - **Per suku kata** (`Mora`): memecah hiragana & katakana per mora (`あ`/`a`, `ん`/`n`, `た`/`ta`, `メ`/`me`, `ロ`/`ro`, `ディ`/`di`) dan memisahkan bacaan kanji per mora (`yo·ppa·ra·u`).
4. **Pre-annotation zero-delay**: Seluruh baris `LyricDocument` ditokenisasi saat lirik dimuat/diimpor dan disimpan di `lyrics_cache.json` sehingga pergantian baris saat playback tampil instan (`0ms` pop-in). Untuk lirik non-Jepang, slot romaji disembunyikan.

## 4. Component Stylings

### Buttons & Controls
- **Dark Pill (`9999px`)**: Latar `#1F1F1F` (hover `#272727`), teks `#FFFFFF`, padding `6px 14px`, font `12px` weight `700`. Dipakai untuk pemilih sumber, tombol **Semat**, tombol opsi pengaturan, dan kontrol offset `−100ms` / `+100ms`.
- **Active Green Pill (`9999px`)**: Latar `#1ED760`, teks `#000000`, font `700`. Menandai tombol **Semat** aktif atau status toggle utama.
- **Circular Icon Button (`50%`)**: Ukuran `36 × 36 px` (atau `34 × 34 px` kompak), latar `#1F1F1F`, radius `50%`, dipakai untuk tombol pengaturan (`⚙`).
- **Outlined Pill**: Latar transparan, garis tepi `1px solid #4D4D4D` (fokus `#7C7C7C`), teks `#FFFFFF` / `#B3B3B3`.

### Lyric Stage Card & Karaoke Motion
- **Preset Gaya Blok**: Empat pilihan di menu **Atur** — **Wine** (`#3B1720` / furigana `#E0869A`), **Gelap** (`#1E1E1E` / `#1ED760`), **Malam** (`#17223B` / `#8FB8FF`), dan **Bening** (kaca tipis transparan).
- **Opasitas Terpisah (`0%–100%`)**: **Opasitas blok** (`card_opacity`, default `92%`) dan **Opasitas jendela** (`bg_opacity`, default `88%`) diatur independen sehingga pengguna bisa membuat mode *floating karaoke* penuh (jendela `0%` + blok `80%`, atau sebaliknya). Saat opasitas blok `< 5%`, bayangan kartu otomatis dimatikan.
- **Animasi Transisi Karaoke (opsional lewat toggle `Animasi`, aktif secara default, mematuhi `reduce_motion`)**:
  - **Baris aktif**: meluncur naik (`14px → 0px`) sambil *fade-in* (`340ms`, `ease_out_quint`) pada native refresh rate lewat `AnimationExt::with_animation`.
  - **Gema baris sebelumnya**: baris sebelumnya tampil lembut di atas kartu dan meluncur pudar (`320ms`, `ease_out_quint`).
  - **Antisipasi baris berikutnya + romaji**: baris berikutnya tampil di bawah kartu lengkap dengan romaji ringkas di bawahnya (mengikuti mode **Per kata** atau **Per suku kata** saat romaji aktif), meluncur halus saat berganti, dan meningkat kontrasnya `650ms` menjelang timestamp masuk sebagai aba-aba bernyanyi.
- Bila belum ada lirik aktif, kartu digantikan teks status terpusat (`#B3B3B3`).

### Embedded Window Header & Overlay Popovers
- **Satu Kanvas Transparan Utuh**: Jendela memakai `appears_transparent: true` dan `WindowBackgroundAppearance::Transparent` dengan sudut jendela `14px`, garis tepi kaca halus `rgba(255,255,255,0.08)`, tanpa pita header/footer terpisah.
- **Header Terpadu (`44px`, transparan)**: Area drag (`WindowControlArea::Drag`) di judul & artis; sisi kanan memakai *ghost pill* tenang (**Sumber**, **Semat** / **Disematkan**, **Atur**) serta kontrol jendela tertanam (**Minimize `−`**, **Tutup `×`**).
- **Popover Mengambang (`absolute`)**: Panel pemilih sumber dan pengaturan memakai label sentence-case (tanpa ALL-CAPS) dan muncul mengambang di kanan atas dengan backdrop klik-tutup tanpa menggeser kartu lirik.
- **Cache Lirik & Token Lokal**: Setiap lagu yang berhasil ditemukan dari penyedia online maupun impor `.lrc` disimpan lengkap bersama token furigana & romajinya di `lyrics_cache.json`.

### Status & Voice (Bahasa Indonesia)

| Keadaan | Tampilan |
|---|---|
| Belum ada sesi | "Putar musik untuk menampilkan lirik." |
| Sesi berganti | Perbarui judul dan tampilkan "Mencari lirik…" |
| Lirik sinkron | Kartu lirik aktif + status "Lirik tersinkron" |
| Dijeda | Pertahankan baris & posisi terakhir; tampilkan status sesuai state |
| Lirik tanpa timestamp / tanpa timeline | Mode baca gulir dengan status "Lirik tanpa sinkronisasi" |
| Instrumental | "Lagu instrumental." |
| Lirik lokal | Status "Lirik lokal" |
| Pencarian online mati | "Pencarian online nonaktif." |
| Lirik belum ditemukan | "Lirik belum ditemukan." (tersedia **Impor .lrc**) |
| Pencarian gagal | "Lirik tidak dapat dimuat." (warna semantik `#F3727F`) |

## 5. Layout Principles

- **Ukuran jendela**: Awal `680 × 400` px logis, minimum `420 × 300` px logis, frameless transparan dengan opasitas latar yang dapat diatur (`25%–100%`, default `88%`).
- **Struktur vertikal**:
  1. **Embedded Header (`#181818` transparan, tinggi `46px`)**: Area drag judul & artis di kiri; tombol pill **Sumber**, **Semat**, **Atur**, dan kontrol jendela (`−`, `×`) di kanan.
  2. **Area Lirik (`#121212` transparan, `flex-1`)**: Kartu lirik `#3B1720` di tengah beserta pratinjau baris berikutnya di bawah kartu, atau area gulir untuk mode baca.
  3. **Footer Slim (`32px`) + Progress Bar (`3px`)**: Status & asal lirik di kiri, waktu tabular di kanan, dan bilah progres `#1ED760` di tepi bawah.
  4. **Overlay Mengambang (saat dibuka)**: Panel sumber atau pengaturan mengambang di kanan atas tanpa menggeser layout lirik.
- **Border Radius Scale**:
  - `6px`: Item daftar menu / bar kecil
  - `8px`: Popover, panel pengaturan
  - `12px`: Kartu lirik aktif
  - `9999px`: Tombol pill
  - `50%`: Tombol ikon lingkaran

## 6. Depth & Elevation

| Level | Treatment | Use |
|---|---|---|
| Base (Level 0) | `#121212` | Latar utama area lirik |
| Surface (Level 1) | `#181818` / `#1F1F1F` | Header, footer, mode baca, tombol pill |
| Content Stage | `#3B1720` + `0 8px 8px rgba(0,0,0,0.3)` | Kartu lirik aktif |
| Elevated (Level 2) | `#252525` + `0 8px 8px rgba(0,0,0,0.3)` | Panel sumber & pengaturan |
| Dialog (Level 3) | `#252525` + `0 8px 24px rgba(0,0,0,0.5)` | Overlay / menu fokus |

## 7. Do's and Don'ts

### Do
- Gunakan latar gelap pekat (`#121212`–`#1F1F1F`) dengan kedalaman lewat variasi gradasi arang.
- Gunakan **Spotify Green (`#1ED760`)** hanya untuk status aktif, pin aktif, dan progres playback.
- Tampilkan furigana **hanya** di atas token yang memiliki kanji dan letakkan romaji sebagai satu baris rapi di bawah teks asli.
- Pakai bentuk pill (`9999px`) untuk tombol aksi dan lingkaran (`50%`) untuk tombol ikon.
- Pertahankan navigasi keyboard (`Tab`, `Shift+Tab`, `Enter`/`Space`, `Esc`) dan peran aksesibilitas GPUI.

### Don't
- Jangan menempatkan romaji per kata di atas token Jepang karena memecah jarak antarhuruf.
- Jangan memakai warna aksen hijau sebagai latar besar atau dekorasi pasif.
- Jangan memakai tombol kotak tajam untuk kontrol utama.
- Jangan menambahkan panel promosi, teks berjalan (marquee), atau dashboard berlebihan di luar kebutuhan membaca lirik.

## 8. Responsive Behavior

- **Lebar standar (`>= 560px`)**: Header menampilkan judul, artis, dan tiga kontrol di kanan dengan nyaman; kartu lirik menampilkan teks utama `28px` dalam satu atau dua baris yang terbungkus rapi.
- **Lebar minimum (`420 × 300px`)**: Padding mengecil secara proporsional; kelompok kata Jepang+furigana tetap membungkus antar-token tanpa memotong kanji; pratinjau baris berikutnya menyesuaikan ruang yang tersisa.
- **Mode baca (unsynced)**: Kontainer kartu bergulir vertikal menampilkan seluruh baris lirik pada `#181818` dengan jarak baris yang nyaman dibaca.

## 9. Agent Prompt Guide

### Quick Color Reference
- Background: `#121212`
- Surface / Header / Footer: `#181818`
- Interactive Pill: `#1F1F1F` (hover `#272727`)
- Elevated Panel: `#252525`
- Lyric Card: `#3B1720` (furigana `#E0869A`, lyrics `#FFFFFF`, romaji `#B3B3B3`)
- Accent: `#1ED760`
- Primary Text: `#FFFFFF`
- Secondary Text: `#B3B3B3`
- Error Text: `#F3727F`

### Iteration Guide
1. Mulai dari kanvas `#121212` dan bar `#181818` agar antarmuka tenang.
2. Bungkus lirik aktif dalam kartu `#3B1720` beradius `12px` dengan hirarki: furigana di atas kanji → teks asli putih tebal → romaji abu-abu di bawah.
3. Gunakan pill (`9999px`) dan lingkaran (`50%`) untuk seluruh tombol kontrol.
4. Pakai `#1ED760` secara hemat hanya pada elemen aktif dan progres playback.
