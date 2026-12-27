# ytd-mt &nbsp;  &nbsp; <a href="#linux"><img src="docs/os-linux.svg" alt="Linux" width="28" height="28" align="absmiddle"></a>

[English](readme.md) | [中文（简体）](readme.zh-CN.md) | [हिन्दी](readme.hi.md) | [Русский](readme.ru.md) | [Español](readme.es.md) | [العربية](readme.ar.md) | **Bahasa Indonesia**

**Pengunduh video desktop dengan GUI yang bisa diatur dan CLI**, berbasis [yt-dlp](https://github.com/yt-dlp/yt-dlp) dan [ffmpeg](https://ffmpeg.org). Tempel link, lihat pratinjau, pilih yang Anda inginkan, lalu pantau antrean unduhannya.

![ytd-gui-mt dengan tema amber: antrean dengan video sebuah film yang diambil lewat empat koneksi, masing-masing dengan kecepatannya, di atas trek audio film itu yang sudah selesai](docs/queue-mt.png)

> [!NOTE]
> **Ini adalah fork dari [danted4/ytd](https://github.com/danted4/ytd), dinamai ytd-mt mengikuti nama programnya (`ytd-mt` dan `ytd-gui-mt`).** Program aslinya ada di sana. Halaman ini menjelaskan dulu apa yang ditambahkan fork ini dan cara mendapatkannya. Setelah itu baru manual paket dasar ytd, dengan tambahan fork yang sudah ditulis di dalamnya.

## Apa yang ditambahkan fork ini

### Beberapa koneksi untuk setiap aliran

Pada build ini (bernama `-mt`), [aria2c](https://github.com/abcfy2/aria2-static-build) mengambil setiap aliran https dengan jumlah koneksi sebanyak yang diizinkan pengaturan → downloads → **connections per download** (1 sampai 16, 4 jika tidak diubah; 1 berarti memakai pengunduh bawaan yt-dlp; di CLI: `--connections N`). Setiap permintaan sekitar 4 MiB. Jadi kalau ada koneksi yang terputus atau melambat, hanya potongannya sendiri yang tertahan, sementara koneksi lain tetap berjalan; saat dijalankan lagi nanti, unduhan dilanjutkan dari potongan yang sudah ada. aria2c dipasang bersama alat-alat lain saat pertama kali dipakai. Saat diuji pada jaringan yang memutus setiap koneksi setelah 6 MiB, empat koneksi menyelesaikan berkas 64 MiB dalam 9 detik, sedangkan pengunduh bawaan yt-dlp butuh 147 detik. Pada jaringan yang bersih, hasilnya tidak lebih cepat. Unduhan dengan pemotongan tidak dipecah, dan di macOS tidak ada yang dipecah (tidak ada build aria2c untuk sistem itu).

Baris tugas di antrean menampilkan apa yang dikerjakan koneksi-koneksinya:

- peta potongan berkas, dengan potongan yang sudah diunduh menyala;
- berapa koneksi yang dipakai dari jumlah yang diizinkan (`4 connections`, atau `1 of 4 connections` kalau server memberi jumlah yang lebih sedikit);
- kecepatan tiap koneksi;
- berapa koneksi yang harus dibuka kembali setelah putus (`no reconnects` kalau tidak ada).

Kecepatan dan sisa waktu dihitung dari dua puluh detik terakhir seluruh tugas; kedua aliran pada penggabungan ikut dihitung. ytd mengenali koneksi yang tetap terbuka tetapi tidak membawa apa pun: setelah 30 detik tanpa satu byte pun, unduhan dimulai lagi dari potongan yang sudah ada.

![Tab downloads pada halaman pengaturan dengan tema amber: unduhan bersamaan, connections per download dengan pilihan 4, dan sakelar sampul](docs/settings-mt.png)

### Unduhan yang tetap berhasil meski koneksi buruk

- yt-dlp menyambung ulang aliran yang terputus sampai 20 kali, dengan jeda 1 sampai 10 detik di antaranya (`reconnecting (3/20): connection reset`). Kalau pada akhirnya menyerah juga, ytd menjalankan unduhan lagi dari berkas parsial (**retrying**, dengan alasan dan waktu percobaan berikutnya). Tugas baru gagal setelah tujuh percobaan berturut-turut tanpa satu byte pun.
- Kalau koneksi terputus, ytd membaca ulang halaman video (setelah 2, 4, dan 8 detik), alih-alih langsung gagal.
- Video yang datang dalam fragmen tidak pernah disimpan dalam keadaan ada fragmen yang hilang.
- **pause** dan **stop** tetap berfungsi selama tugas menunggu, dan di CLI juga begitu.

### Bahasa tiap trek audio

Audio sebuah video bisa tersedia dalam beberapa bahasa, dan sebelumnya tidak ada yang menunjukkan mana yang mana. Sekarang setiap aliran audio diakhiri dengan bahasanya (`130 kbps · m4a · mp4a · German · 8.96 MB`), baik di daftar pilihan, di prompt, maupun di `ytd-mt formats`. Kartu menyebutkan dalam bahasa apa audio itu tersedia (`audio: American English (original) · French · German · …`). Kalau video memiliki sulih suara, trek asli videonya didahulukan. Baris di antrean juga menampilkan bahasanya (`MP3 · English`). Saat unduhan dimulai, ytd meminta trek yang Anda pilih berdasarkan bahasanya, karena yt-dlp memberi nomor baru pada trek-trek video seperti itu setiap kali membaca halamannya.

```text
$ ytd-mt formats https://www.youtube.com/watch?v=0e3GPea1Tyg
$456,000 Squid Game In Real Life!
audio: American English (original) · Russian · Indonesian · Portuguese · Marathi · Polish · Hindi · Italian · Arabic · Thai · Vietnamese · …
id           type   details
249-drc      audio  49 kbps · webm · opus · American English (original) · stable volume · 9.07 MB
249-0        audio  50 kbps · webm · opus · French · 9.16 MB
249-1        audio  50 kbps · webm · opus · German · 9.17 MB
249-2        audio  50 kbps · webm · opus · Japanese · 9.19 MB
249-3        audio  50 kbps · webm · opus · Simplified Chinese · 9.23 MB
…
```

![Pilihan audio pada kartu, sedang terbuka: enam aliran film itu, masing-masing diakhiri dengan bahasanya](docs/audio-mt.png)

### Perbaikan kecil

- Nama berkas mempertahankan huruf dari semua bahasa.
- Chromium yang dipasang sebagai snap (dari Ubuntu) bisa dipakai untuk login YouTube.
- Readme ini menjelaskan cara menjalankan GUI di distribusi Linux yang lebih lama.

## GUI yang bisa diatur

Semua ini diatur di halaman pengaturan (ikon roda gigi di kanan atas) atau di kartu pratinjau:

- **appearance:** salah satu dari lima tema warna (merah, hijau, amber, biru, violet), dan di macOS seberapa kuat warna tema memberi rona pada jendela buram.
- **downloads:** berapa unduhan yang berjalan bersamaan (1 sampai 4), **connections per download** (1, 2, 4, 8, atau 16), dan apakah berkas diberi sampul, tag, serta bab.
- **setiap unduhan:** folder; MP4, MP3, hanya video, atau satu berkas; kualitas dan bahasa tiap aliran; nama berkas; serta pemotongan.
- **YouTube sign-in:** akun browser mana yang dipakai saat YouTube meminta Anda membuktikan bahwa Anda bukan bot, atau sebuah berkas cookies.txt.
- **updates:** versi alat-alat dan **update tools** (build ini tidak memperbarui dirinya sendiri).

Antrean bisa dicari, dan tiap barisnya bisa dijeda, dilanjutkan, dihentikan, dibuka, atau dihapus. Daftarnya tetap tersimpan saat program dijalankan lagi.

![ytd-gui-mt dengan tema amber: pratinjau Big Buck Bunny dengan pilihan video dan audio, setiap aliran diakhiri bahasanya, serta antrean tempat video film itu diambil lewat empat koneksi di atas dua baris yang sudah selesai](docs/gui-mt.png)

Tangkapan layar memakai film open source dari Blender Studio (Creative Commons).

## Cara mendapatkan fork ini

**Linux, x86_64.** [Rilis terbaru](https://github.com/PurrSir/ytd-mt/releases/latest) memuat program yang sudah dikompilasi:

| Berkas | Keterangan |
|---|---|
| `ytd-mt_4.1.12-mt_amd64.deb` | untuk Debian dan Ubuntu: kedua program dan satu entri menu. `sudo apt install ./ytd-mt_4.1.12-mt_amd64.deb` juga memasang pustaka yang dibutuhkan GUI |
| `ytd-mt-4.1.12-mt-linux-x86_64.tar.gz` | untuk distribusi lain mana pun: kedua program yang sama, entri menu, dan `install.sh` yang menyalin semuanya ke `~/.local` untuk Anda |
| `ytd-mt`, `ytd-gui-mt` | programnya satu per satu |
| `SHA256SUMS` | checksum semua berkas di atas |

**Sistem yang didukung.** Linux pada x86_64 dengan glibc 2.35 atau lebih baru (untuk CLI saja, 2.34 sudah cukup): Ubuntu 22.04 ke atas, Linux Mint 21 ke atas, Debian 12 ke atas, Fedora 36 ke atas, serta distribusi rolling release. Program ini tidak bisa dijalankan di Ubuntu 20.04, Debian 11, RHEL 8, atau versi yang lebih lama, di mesin 32-bit dan ARM, maupun di Alpine, macOS, atau Windows. Build ini dibuat dan diuji di Ubuntu 24.04, dan CLI juga pernah dijalankan dengan libc dari Ubuntu 22.04. Pada glibc yang lebih lama dari 2.39, setiap kali program dimulai sistem menampilkan satu baris soal versi lemah `GLIBC_2.39` yang tidak ditemukan; itu tidak berbahaya. GUI membutuhkan OpenGL dan beberapa pustaka X (`libgl1`, `libegl1`, `libx11-6`, `libx11-xcb1`, `libxi6`, `libxcursor1`, `libxrender1`, `libxkbcommon0`, `libxkbcommon-x11-0`, `libwayland-client0`, `libwayland-egl1`), yang sudah ada di setiap desktop.

Paketnya hanya berisi kedua program itu. Saat pertama dijalankan, ytd-mt sendiri yang mengunduh yt-dlp, ffmpeg, deno, dan aria2c, masing-masing diperiksa dengan checksum dari penerbitnya, seperti pada program aslinya.

**Sistem lain, atau distribusi yang lebih lama:** build dari source code (Rust 1.85 atau lebih baru; di Linux GUI membutuhkan GTK 3; lihat [Build dari source code](#build-dari-source-code)):

```bash
git clone --branch multi-thread https://github.com/PurrSir/ytd-mt.git
cd ytd-mt
cargo build --release --locked --bin ytd-mt
cargo build --release --locked --features gui --bin ytd-gui-mt
```

Program hasilnya adalah `target/release/ytd-mt` dan `target/release/ytd-gui-mt`. Keduanya tidak pernah memperbarui dirinya sendiri (pembaruan akan menggantinya dengan ytd biasa). Keduanya berbagi pengaturan, cookie, dan antrean dengan ytd biasa, jadi jangan jalankan keduanya bersamaan. Di bawah ini, baca `ytd` sebagai `ytd-mt` dan `ytd-gui` sebagai `ytd-gui-mt`.

Branch fork ini: `multi-thread` adalah build ini; `fixes` adalah program asli dengan nama aslinya, ditambah apa yang dijelaskan di bagian [Unduhan yang tetap berhasil meski koneksi buruk](#unduhan-yang-tetap-berhasil-meski-koneksi-buruk) dan [Perbaikan kecil](#perbaikan-kecil); `main` mengikuti program asli.

## Manual paket dasar ytd

| Platform&nbsp;/&nbsp;sistem | Cara mendapatkan | Catatan |
|---|---|---|
| <img src="docs/os-linux.svg" alt="Linux" width="22" height="22" align="absmiddle">&nbsp;**[Linux](#linux)** | [Rilis](https://github.com/danted4/ytd/releases/latest): `ytd-gui-x86_64-unknown-linux-gnu` (GUI), `ytd-x86_64-unknown-linux-gnu` (CLI) | x64; GUI membutuhkan GTK&nbsp;3 |
| **[Windows](#windows)** | [Rilis](https://github.com/danted4/ytd/releases/latest): `ytd-gui-x86_64-pc-windows-msvc.exe` (GUI), `ytd-x86_64-pc-windows-msvc.exe` (CLI) | Windows 10/11, x64 |
| **[macOS](#macos)** | [Rilis](https://github.com/danted4/ytd/releases/latest): `ytd-gui-<arch>-apple-darwin.app.zip` (GUI), `ytd-<arch>-apple-darwin` (CLI); `aarch64` atau `x86_64` | Apple silicon dan Intel |

**ytd gui**

![ytd gui dengan tema violet: kotak link yang kosong dengan tombol tempel dan folder unduhan di bagian atas, pratinjau video dengan pilihan format, serta antrean dengan satu unduhan yang sedang berjalan dan satu yang sudah selesai](docs/gui-4.1.12.png)

<table>
   <tr>
   <th>
      antrean (tema phosphor)
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/queue-4.1.0.png" alt="Antrean dengan tema phosphor hijau beserta kotak pencarian: satu unduhan dijeda dan tiga sudah selesai">
   </td>
   </tr>
   <tr>
   <th>
      pengaturan (tema violet)
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/settings-4.1.0.png" alt="Halaman pengaturan dengan tema violet: tab appearance, downloads, YouTube sign-in, dan updates, dengan tema warna dan pengaturan window tint untuk macOS">
   </td>
   </tr>
   <tr>
   <th>
      youtube sign-in (ketika YouTube meminta bukti bahwa Anda bukan bot)
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/signin-4.1.0.png" alt="Kartu YouTube sign-in yang mencantumkan browser yang ditemukan di komputer dan impor cookies.txt">
   </td>
   </tr>
   <tr>
   <th>
      ytd cli
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/cli-4.1.0.png" alt="ytd get mengunduh klip mp3 30 detik dari baris perintah">
   </td>
   </tr>
</table>

Tangkapan layar memakai film open source dari Blender Studio (Creative Commons).

## Prasyarat

- **Tidak perlu memasang apa pun.** Saat pertama dijalankan, ytd mengunduh yt-dlp, ffmpeg, dan deno (runtime JavaScript yang dipakai yt-dlp untuk YouTube) ke foldernya sendiri. ytd memeriksa setiap berkas dengan checksum SHA-256 dari penerbitnya.
- **ffmpeg selalu milik ytd sendiri:** ytd memasang ffmpeg sendiri walaupun ffmpeg sudah terpasang di komputer (di PATH, atau dari `brew install ffmpeg`), supaya penggabungan dan pemotongan di semua komputer memakai build yang sama. Di macOS, ffmpeg itu berasal dari build statis milik ytd ([danted4/ffmpeg-macos](https://github.com/danted4/ffmpeg-macos), GPL); di Windows dan Linux, dari rilis `latest` yang terus diperbarui milik [FFmpeg-Builds/FFmpeg-Builds](https://github.com/FFmpeg-Builds/FFmpeg-Builds) (dahulu BtbN/FFmpeg-Builds). ffmpeg yang sudah ada di komputer hanya dipakai sampai ffmpeg milik ytd terpasang, atau selama pemasangan itu gagal (misalnya saat offline), dan ytd memberi tahu hal itu.

## Windows

1. Buka [rilis terbaru](https://github.com/danted4/ytd/releases/latest).
2. Unduh GUI dan/atau CLI:
   - GUI: `ytd-gui-x86_64-pc-windows-msvc.exe`
   - CLI: `ytd-x86_64-pc-windows-msvc.exe`
3. Klik dua kali `.exe` milik GUI, atau jalankan CLI dari PowerShell atau Command Prompt.

> [!IMPORTANT]
> Windows SmartScreen sering menampilkan **Windows protected your PC**, karena build-nya tidak ditandatangani secara digital. Berkas `.exe` itu tidak bermasalah; yang menghentikannya SmartScreen.
>
> | ⚠️ | Lakukan ini atau aplikasinya **tidak akan pernah bisa dimulai** |
> |---:|:---|
> | 1️⃣ | Klik **More info** |
> | 2️⃣ | Klik **Run anyway** |

Kalau Explorer masih memblokir berkasnya: klik kanan berkas itu → **Properties** → centang **Unblock** → **OK**, lalu jalankan lagi.

## macOS

1. Buka [rilis terbaru](https://github.com/danted4/ytd/releases/latest) dan unduh berkas untuk Mac Anda (Apple silicon `aarch64`, Intel `x86_64`):
   - GUI: `ytd-gui-<arch>-apple-darwin.app.zip`, atau biner biasa `ytd-gui-<arch>-apple-darwin`
   - CLI: `ytd-<arch>-apple-darwin`
2. **GUI:** klik dua kali `.app.zip` untuk mengekstrak **`ytd.app`**, lalu seret ke **Applications**. Build-nya tidak ditandatangani, jadi hapus atribut karantina yang melekat pada unduhan dari GitHub:

   ```bash
   xattr -dr com.apple.quarantine /Applications/ytd.app
   open /Applications/ytd.app
   ```

   Kalau macOS masih memblokirnya ("Apple cannot check it for malicious software"): klik kanan **ytd** → **Open** → **Open**, atau buka **System Settings → Privacy & Security** → **Open Anyway**.

3. **CLI** (atau biner biasa GUI):

   ```bash
   chmod +x ytd-aarch64-apple-darwin
   xattr -d com.apple.quarantine ytd-aarch64-apple-darwin
   ./ytd-aarch64-apple-darwin
   ```

Jika pembaruan otomatis aktif, mulai versi 4.1.2 `ytd.app` memperbarui dirinya sendiri di tempat (ia mengganti binernya, mencantumkan versi baru, dan menandatangani aplikasinya lagi). Versi 4.1.1 ke bawah hanya memberi tahu kalau ada versi baru, jadi pasang 4.1.2 secara manual satu kali. Pindahkan dulu `ytd.app` ke Applications: aplikasi yang dijalankan dari Downloads (atau dari folder yang tidak bisa Anda tulisi) hanya memberi tahu adanya pembaruan.

## Linux

1. Buka [rilis terbaru](https://github.com/danted4/ytd/releases/latest).
2. Unduh GUI dan/atau CLI:
   - GUI: `ytd-gui-x86_64-unknown-linux-gnu`
   - CLI: `ytd-x86_64-unknown-linux-gnu`
3. Jadikan kedua berkas itu bisa dieksekusi:

   ```bash
   chmod +x ytd-gui-x86_64-unknown-linux-gnu ytd-x86_64-unknown-linux-gnu
   ```

4. **Hanya GUI:** pasang GTK 3 dan pustaka xcb. Di Debian/Ubuntu:

   ```bash
   sudo apt install libgtk-3-0 libxkbcommon0 libxcb-render0 libxcb-shape0 libxcb-xfixes0
   ```

   CLI tidak membutuhkan semua itu.

5. Jalankan `./ytd-gui-x86_64-unknown-linux-gnu` atau `./ytd-x86_64-unknown-linux-gnu`.

### Checksum

`SHA256SUMS` di setiap rilis memuat checksum setiap berkas. Anda tidak membutuhkan Rust untuk menjalankan ytd; cara build dari source code dijelaskan di bagian [Build dari source code](#build-dari-source-code).

## GUI

1. Tempel link video dan tekan Enter (atau klik **fetch**). Atau klik ikon papan klip di ujung kotak link yang kosong: ikon itu menempelkan link pertama yang ditemukannya dari yang Anda salin dan langsung mengambilnya.
2. Periksa pratinjau: thumbnail, judul, channel, durasi, dan link (klik untuk menyalin). Link lalu berpindah dari kotak ke pratinjau, jadi kotaknya kosong untuk link berikutnya.
3. Pilih apa yang akan diunduh:
   - **MP4**: video dan audio yang digabung menjadi satu berkas mp4 (disarankan)
   - **MP3**: hanya audio, dikonversi ke mp3
   - **VIDEO**: hanya video, tanpa audio
   - **FILE**: satu aliran yang sudah berisi keduanya (sering kali kualitasnya lebih rendah)

   Berkas mendapat sampul, judul, channel, tanggal, link, dan bab dari videonya, sehingga pemutar musik dan video bisa menampilkannya. Sampul hanya masuk ke MP4 dan MP3 (webm tidak bisa memuatnya), dan klip hasil pemotongan tidak mendapat bab. Matikan ini di pengaturan → **downloads**.
4. Pilih kualitasnya, ganti nama berkas kalau mau, dan jika perlu atur waktu mulai/akhir pemotongan.

   Setiap aliran audio diakhiri dengan bahasanya (`130 kbps · m4a · mp4a · German · 8.96 MB`), dan di bawah judul kartu menyebutkan dalam bahasa apa audio video itu tersedia (`audio: American English (original) · French · German · …`). Kalau video memiliki sulih suara, trek asli videonya didahulukan dalam pilihan audio, lalu trek sulih suaranya menyusul. Saat unduhan dimulai, ytd meminta trek yang Anda pilih berdasarkan bahasanya (yt-dlp memberi nomor baru pada trek-trek seperti itu setiap kali membaca halaman). Baris tugas di antrean menampilkan bahasanya (`MP3 · English`), dan pencarian juga mencakupnya. Kalau hanya bahasa asli video yang diketahui, kartu menampilkan `language: …` sebagai gantinya.
5. Klik **add to queue**, atau **dismiss** untuk membuang pratinjau.

Kalau Anda tidak mengetik nama, berkas dinamai mengikuti judul video: setiap huruf dan angka dipertahankan, dalam bahasa apa pun (`Как заваривать чай — 60 секунд` menjadi `Как-заваривать-чай---60-секунд`), karakter lain menjadi `-`, lalu diikuti tanggal dan waktu. Judul yang terlalu panjang untuk dijadikan nama berkas dipotong tepat di akhir huruf. Nama yang Anda ketik mempertahankan spasi dan tanda bacanya; hanya karakter yang tidak bisa ditampung oleh nama berkas di sebagian sistem (`< > : " / \ | ? *`) yang menjadi `-`.

Saat kotak berisi teks, ikon papan klip berubah menjadi **×**. Ikon itu (atau Esc) mengosongkan kotak dan membatalkan link yang sedang dimuat atau yang gagal. Pratinjau yang sudah tampil tetap di sana sampai Anda menambahkannya, membuangnya, atau mengambil link lain yang berhasil dimuat.

Folder di bawah kotak link adalah tujuan unduhan. Klik untuk memilih folder lain. Unduhan yang sudah ada di antrean tetap memakai foldernya.

Antrean:

- Kalau antrean kosong, hanya ada satu baris di tengah jendela.
- Unduhan berjalan paralel, sampai batas yang diatur di pengaturan (bawaan 2).
- **Ini build multi-thread (`-mt`).** aria2c mengambil setiap aliran dengan jumlah koneksi sebanyak yang diizinkan pengaturan → downloads → **connections per download** (4 kalau tidak diubah; 1 berarti memakai pengunduh bawaan yt-dlp). Setiap permintaan sekitar 4 MiB, jadi koneksi yang terputus atau melambat hanya menahan potongannya sendiri sementara yang lain tetap berjalan. Selama sebuah aliran dipecah, barisnya menampilkan peta berkas (satu kolom untuk beberapa potongan, dengan potongan yang sudah diunduh menyala; berkas dimulai dari kiri), berapa koneksi yang dipakai dari jumlah yang diizinkan (`4 connections`, atau `1 of 4 connections` kalau server memberi jumlah yang lebih sedikit), kecepatan tiap koneksi kalau ada beberapa, dan berapa koneksi yang harus dibuka kembali setelah putus (`no reconnects` kalau tidak ada). Kecepatan dan sisa waktu dihitung dari dua puluh detik terakhir seluruh tugas; kedua aliran pada penggabungan ikut dihitung, dan angkanya ditampilkan sebagai perkiraan (`eta ~1 minute 52 seconds`). Kalau ada koneksi yang tetap terbuka tanpa membawa apa pun, unduhan dimulai lagi dari potongan yang sudah ada setelah 30 detik tanpa satu byte pun, sama seperti setelah koneksi terputus. aria2c dipasang bersama alat-alat lain saat pertama kali dipakai. Unduhan dengan pemotongan tidak dipecah. Build ini tidak pernah memperbarui dirinya sendiri, dan berbagi pengaturan, cookie, serta antrean dengan ytd biasa, jadi jangan jalankan keduanya bersamaan.
- Unduhan baru menampilkan **starting** dengan bilah bergeser selama yt-dlp membaca halaman video, lalu **downloading** dengan progresnya. Unduhan yang dipotong tidak punya ukuran sampai selesai, jadi bilahnya terus bergeser. Kalau audionya ternyata lebih pendek dari videonya (YouTube bisa memutus koneksi saat ffmpeg mengenkode ulang potongan yang panjang), ytd mengganti nama berkasnya menjadi `"<name> (short audio)"` dan mengunduhnya sekali lagi. Kalau berkas kedua terpotong dengan cara yang sama, berarti audio asli videonya memang lebih pendek: ytd menyimpan berkas kedua itu dan menghapus yang bertanda. Kalau tidak, tugas gagal dengan alasan itu dan menyimpan berkas yang lebih panjang dengan nama bertanda tersebut; mencoba tugas itu lagi berarti mengunduhnya lagi. **merging** dan **converting** tampil selama ffmpeg menyelesaikan berkas, lalu **embedding** selama sampul dan tag dimasukkan. Kalau sampul tidak bisa ditambahkan, berkas disimpan tanpa sampul dan barisnya menampilkan **saved without cover**; kalau tag tidak bisa ditambahkan, berkas disimpan tanpa tambahan apa pun (**saved without cover, tags or chapters**).
- **pause** menyimpan berkas parsialnya, dan **resume** melanjutkan dari situ. **stop** membatalkan unduhan dan menghapus berkas parsialnya.
- **Mencoba lagi saat koneksi terus putus.** Saat koneksi putus, yt-dlp menyambung ulang sendiri: 20 percobaan, dengan jeda 1 sampai 10 detik di antaranya, dan barisnya menampilkan **reconnecting (3/20): connection reset**. Kalau pada akhirnya menyerah juga, tugas menampilkan **retrying** dengan alasan dan waktu percobaan berikutnya (5 detik, lalu 10, 20, 40, 60, dan 60), dan yt-dlp dijalankan lagi dari berkas parsial. Percobaan yang berhasil membawa byte tambahan membuat jeda itu dihitung dari awal lagi, jadi unduhan pada koneksi yang putus setiap beberapa menit tetap bisa selesai. Tugas baru gagal setelah tujuh percobaan berturut-turut tanpa satu byte pun. Saat itu tugas menampilkan alasannya dan sudah berapa lama ia mencoba. **pause** dan **stop** tetap berfungsi selama tugas menunggu. Kegagalan pada video itu sendiri (privat, dihapus, formatnya tidak ada) tidak dicoba lagi. Kalau koneksi putus saat ytd membaca halaman sebuah link, ytd mencoba lagi dengan cara yang sama (setelah 2, 4, dan 8 detik).

Video yang datang dalam fragmen (HLS, DASH) tidak pernah disimpan dalam keadaan ada fragmen yang hilang. Kalau ada fragmen yang tidak bisa diunduh, tugas gagal dan dimulai lagi dari fragmen itu, alih-alih yt-dlp melewatinya dan menyelesaikan berkas tanpa fragmen tersebut.
- **search** menyaring daftar berdasarkan judul, link, folder, jenis, tanggal, atau status. Esc mengosongkannya.
- Klik judul untuk membuka foldernya. Daftarnya tetap tersimpan saat program dijalankan lagi.

Bilah atas:

- Judulnya **ytd**, lalu versi dan **by danted4**. **ytd** kembali ke tampilan unduhan, versi membuka rilisnya di GitHub, dan **danted4** membuka profil GitHub pembuatnya.
- Tanda centang berarti alat-alatnya sudah siap.
- **auto-update** (nonaktif secara bawaan) menjaga ytd dan alat-alatnya tetap mutakhir dari GitHub Releases. Versi baru diunduh dengan toast yang menunjukkan progres. Lalu sebuah banner menawarkan **restart now** (unduhan yang sedang berjalan dijeda dan setelahnya tetap dijeda; di macOS aplikasi dimulai ulang di tempat, dengan ikonnya di Dock tetap ada) atau **later** (versi baru jalan saat program dimulai berikutnya).
- Ikon roda gigi membuka halaman pengaturan. Pengaturan punya empat tab:
  - **appearance**: tema warna, dan di macOS **window tint** (seberapa kuat warna tema memberi rona pada jendela buram; terkunci di 100% saat layar penuh)
  - **downloads**: unduhan bersamaan, dan **add cover, tags and chapters** (menambahkan sampul, tag, dan bab; aktif secara bawaan)
  - **YouTube sign-in**: lihat di bawah
  - **updates**: auto-update, versi alat, **update tools**, dan **open tools folder**. Saat **update tools** ditekan, aplikasi menghubungi GitHub dan hanya mengunduh alat yang hilang (ffprobe yang hilang juga dihitung) atau tertinggal dari rilis terbarunya; kalau tidak ada, aplikasi memberi tahu bahwa semuanya sudah mutakhir. Di Windows dan Linux, ffmpeg dianggap tertinggal begitu build-nya berumur 30 hari, karena penerbitnya merilis build baru setiap hari. Untuk memperbaiki alat yang rusak, hapus alat itu lewat **open tools folder** lalu tekan **update tools**, atau jalankan `ytd tools update --force`.
- Bilah tipis di sepanjang bagian bawah berisi link ke **GitHub** (halaman issues, untuk melaporkan masalah) dan server **Discord** milik ytd (undangan yang bisa dipakai siapa saja untuk bergabung dan membahasnya). Toast tampil di atasnya.

Di macOS jendelanya bergaya kaca buram, seperti di torrenter. Di Windows dan Linux jendelanya tetap tidak tembus pandang.

### "Sign in to confirm you're not a bot"

YouTube kadang meminta sebuah komputer membuktikan bahwa ia bukan bot, terutama setelah banyak mengunduh. Saat itu ytd menampilkan **YouTube wants a signed-in browser**, yang mencantumkan browser yang terpasang di komputer Anda:

- Pilih browser yang Anda pakai untuk YouTube. ytd membaca cookie YouTube browser itu dari profilnya di disk (tidak ada jendela browser yang dibuka) dan mengirimkannya hanya ke YouTube: link ke situs lain tidak pernah menerimanya.
- ytd menguji tiap pilihan sebelum menyimpannya. Kalau sebuah pilihan gagal, ytd memberi tahu alasannya dan apa yang harus dilakukan selanjutnya (misalnya: tutup browsernya, atau browser itu mengenkripsi cookie-nya).
- **import cookies.txt…** bisa dipakai dengan browser apa pun: ekspor cookie youtube.com dalam format Netscape (cookies.txt) dengan ekstensi browser cookies.txt, lalu pilih berkasnya.
- Ubah, atau hentikan pemakaiannya, di pengaturan → **YouTube sign-in**.

Browser yang didukung: Firefox, Chrome, Edge, Brave, Opera, Vivaldi, Chromium, Safari, dan Whale. Yang diminta tiap sistem operasi:

- **macOS:** Chrome, Edge, Brave, dan browser Chromium lainnya menyimpan kunci cookie-nya di keychain, jadi macOS meminta kata sandi login Anda saat pertama kali ytd membacanya. Pilih **Always Allow**. Dengan **Allow**, macOS bertanya lagi untuk setiap video, karena setiap pengambilan video dan setiap unduhan membaca cookie itu lagi. Cookie Safari membutuhkan Full Disk Access untuk ytd (System Settings → Privacy & Security). Firefox tidak meminta apa pun.
- **Windows:** Chrome dan browser Chromium lainnya mengunci berkas cookie-nya selama berjalan (sebagian tetap berjalan di system tray setelah jendelanya ditutup), dan versi terbaru mengenkripsi cookie-nya sehingga hanya browser itu sendiri yang bisa membacanya. Menutup browser menghilangkan kunci itu, tetapi tidak enkripsinya. Firefox atau berkas cookies.txt bisa dipakai.
- **Linux:** Browser Chromium menyimpan kuncinya di keyring desktop (GNOME Keyring atau KWallet), yang mungkin meminta dibuka dulu. Chromium yang dipasang sebagai snap (dari Ubuntu) menyimpan profilnya di bawah `~/snap`, dan ytd memberi tahu yt-dlp letaknya.

Hasil ekspor cookies.txt berhenti berfungsi begitu browser yang mengekspornya memperbarui cookie sesi itu, dan YouTube sering melakukannya. Agar hasil ekspornya bertahan lama, eksporlah dari sesi yang tidak dipakai untuk hal lain: buka jendela pribadi, login ke YouTube, buka `youtube.com/robots.txt`, ekspor cookie-nya, lalu tutup jendela pribadi itu tanpa keluar dari akun.

## CLI

```text
ytd                      prompt interaktif (URL, jenis, kualitas, nama, pemotongan)
ytd get <url> [options]  unduh tanpa prompt
ytd formats <url>        daftar format yang ditawarkan sebuah video, masing-masing dengan bahasanya
ytd tools [status|install|update [--force]]
ytd cookies [status|browser <name>|file <path>|off]
```

`ytd tools update` hanya mengunduh alat yang tertinggal dari rilis terbarunya; `--force` memasang ulang semuanya.

Setiap perintah lebih dulu memasang alat yang belum ada pada ytd, termasuk ffmpeg milik ytd sendiri. Selama pemasangan itu belum bisa berjalan (offline, atau GitHub diblokir), setiap perintah mencobanya lagi dan menunggu sampai koneksi kehabisan waktu. Baru setelah itu perintah dilanjutkan dengan peringatan, dengan memakai ffmpeg yang sudah terpasang.

`ytd cookies browser firefox` (atau `file cookies.txt`) menguji login YouTube lewat browser itu dan, kalau berhasil, memakainya sejak saat itu. Untuk satu kali eksekusi, tambahkan `--cookies-from <browser>` atau `--cookies <file>` ke perintah apa pun.

Opsi `ytd get`:

| Opsi | Arti |
|---|---|
| `--kind merged\|audio\|video\|single` | apa yang diunduh (bawaan `merged`) |
| `--video <id\|1080p\|best>` | aliran video (bawaan: terbaik) |
| `--audio <id\|best>` | aliran audio (bawaan: terbaik; pada video yang memiliki sulih suara, trek aslinya) |
| `--name <file>` | nama keluaran, ekstensi boleh tidak ditulis; tanpa opsi ini berkas dinamai mengikuti judul video, seperti di GUI |
| `--start <t>` `--end <t>` | pemotongan, misalnya `3`, `3:00`, atau `1:02:03` |
| `--dir <folder>` | tempat menyimpan |
| `--connections <N>` | koneksi per aliran untuk eksekusi ini (1: pengunduh bawaan yt-dlp; bawaan: mengikuti pengaturan) |
| `--no-embed` | tanpa sampul, tag, atau bab untuk eksekusi ini (bawaannya mengikuti pengaturan **add cover, tags and chapters** di GUI; berlaku untuk semua perintah) |

Contoh: `ytd get https://www.youtube.com/watch?v=jNQXAC9IVRw --kind audio --start 3 --end 0:10`

Ctrl-C membatalkan unduhan dan menghapus berkas parsialnya.

Pada koneksi yang terus putus, ytd menjalankan unduhan lagi dari berkas parsialnya, seperti di GUI (lihat **Mencoba lagi saat koneksi terus putus** di atas), dan membaca ulang halaman video setelah 2, 4, dan 8 detik.

## Lokasi penyimpanan

- **Unduhan:** `Downloads/ytd`, atau `Downloads/ytd-downloads` kalau di sana sudah ada berkas bernama `ytd` (misalnya CLI). Ubah lewat folder di bawah kotak link, atau `--dir` di CLI.
- **Unduhan yang belum selesai:** masing-masing menyimpan berkas parsialnya di folder sendiri di bawah `.ytd-parts` di dalam folder unduhan. Menghentikan atau menghapus unduhan hanya menghapus folder itu; berkas yang sudah selesai tidak pernah disentuh.
- **Pengaturan, daftar tugas, dan alat:**
  - Windows: `%APPDATA%\ytd`
  - macOS: `~/Library/Application Support/ytd`
  - Linux: `~/.config/ytd`

## Build dari source code

Butuh Rust 1.85 atau lebih baru.

```bash
cargo run                                  # CLI (ytd-mt di branch ini)
cargo run --features gui --bin ytd-gui-mt  # GUI
cargo test --all-features
```

Di Linux, GUI membutuhkan `libgtk-3-dev libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev`.

Berkas rilis Linux dibuat di Ubuntu versi terbaru dan membutuhkan glibc yang baru: GUI membutuhkan 2.43 atau lebih baru, jadi di distribusi yang lebih lama seperti Ubuntu 24.04 (glibc 2.39) aplikasinya tidak bisa dimulai (`version 'GLIBC_2.43' not found`). Di distribusi tersebut, build dari source code. Hasilnya kemudian terhubung dengan glibc milik komputer itu sendiri.

## Penggunaan yang bertanggung jawab

ytd adalah alat serbaguna yang berbasis yt-dlp. Unduh hanya apa yang berhak Anda unduh: unggahan Anda sendiri, video dengan lisensi yang mengizinkannya (seperti Creative Commons), atau konten yang pemegang haknya mengizinkan Anda untuk menyimpannya.

- Menyimpan video untuk ditonton sendiri secara offline pun tetap bisa melanggar ketentuan sebuah situs. Ketentuan YouTube, misalnya, hanya mengizinkan unduhan di tempat YouTube menyediakan tombol atau link unduh. Hukum hak cipta juga berbeda-beda antarnegara, jadi periksa apa yang berlaku di tempat Anda tinggal.
- Jangan pakai ytd untuk menyebarkan ulang, mengunggah ulang, atau menjual konten orang lain, atau untuk mengakali paywall. ytd tidak mendekripsi media yang dilindungi DRM.
- YouTube sign-in mengirimkan cookie YouTube dari browser Anda sendiri, jadi unduhan dilakukan atas nama akun Anda dan ketentuan YouTube berlaku untuk akun itu.

ytd tidak berafiliasi dengan YouTube, Google, yt-dlp, FFmpeg, atau Deno. Program ini disediakan apa adanya, tanpa jaminan, dan para pembuatnya tidak bertanggung jawab atas penggunaannya; lihat [lisensi](LICENSE).

## Lisensi

[ISC](LICENSE)
