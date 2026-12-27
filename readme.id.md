# ytd-mt &nbsp;  &nbsp; <a href="#windows"><img src="docs/os-windows.svg" alt="Windows" width="28" height="28" align="absmiddle"></a> <a href="#macos"><img src="docs/os-macos.svg" alt="macOS" width="28" height="28" align="absmiddle"></a> <a href="#linux"><img src="docs/os-linux.svg" alt="Linux" width="28" height="28" align="absmiddle"></a>

**English** | [Русский](readme.ru.md) | [中文（简体）](readme.zh-CN.md) | [हिन्दी](readme.hi.md) | [Español](readme.es.md) | [العربية](readme.ar.md) | [Bahasa Indonesia](readme.id.md)

**Pengunduh video desktop dengan antarmuka grafis (GUI) yang dapat Anda atur dan antarmuka baris perintah (CLI)**, dibangun di atas [yt-dlp](https://github.com/yt-dlp/yt-dlp) dan [ffmpeg](https://ffmpeg.org). Tempel tautan, lihat pratinjau, pilih yang Anda inginkan, lalu pantau antrean unduhannya.

![ytd-gui-mt dengan tema amber: antrean berisi video sebuah film yang diambil melalui empat koneksi, masing-masing dengan kecepatannya, di atas trek suara film itu yang sudah selesai](docs/queue-mt.png)

> [!NOTE]
> **Ini adalah fork dari [danted4/ytd](https://github.com/danted4/ytd), dinamai ytd-mt mengikuti nama program-programnya (`ytd-mt` dan `ytd-gui-mt`).** Program aslinya ada di sana. Halaman ini pertama-tama menjelaskan apa yang ditambahkan fork ini dan cara mendapatkannya, lalu memuat readme asli dengan tambahan-tambahan fork yang sudah dituliskan di dalamnya.

## Apa yang ditambahkan fork ini

### Setiap aliran melalui beberapa koneksi

Pada build ini (bernama `-mt`) setiap aliran https diambil oleh [aria2c](https://github.com/abcfy2/aria2-static-build) melalui sebanyak koneksi yang diizinkan oleh pengaturan → downloads → **connections per download** (1 hingga 16, bawaannya 4 jika tidak diubah; 1 berarti pengunduh bawaan yt-dlp sendiri; pada CLI `--connections N`). Setiap permintaan berkisar 4 MiB, sehingga koneksi yang terputus atau melambat hanya menahan potongannya sendiri sementara koneksi lain berjalan terus, dan saat dijalankan lain waktu unduhan berlanjut dari potongan yang sudah ada. aria2c dipasang berdampingan dengan alat-alat lain saat pertama kali dipakai. Terukur pada jaringan yang memutus setiap koneksi setelah 6 MiB: empat koneksi menyelesaikan berkas 64 MiB dalam 9 detik, sedangkan pengunduh bawaan yt-dlp membutuhkan 147 detik. Pada koneksi yang tidak terputus-putus, hasilnya tidak lebih cepat. Pemotongan tidak dipecah, dan di macOS tidak ada yang dipecah (tidak ada build aria2c untuk sistem itu).

Baris di antrean menampilkan apa yang dilakukan koneksi-koneksi itu:

- peta potongan berkas, dengan potongan yang sudah terunduh menyala;
- berapa koneksi yang sedang bekerja dari jumlah yang diizinkan (`4 connections`, atau `1 of 4 connections` jika server memberikan lebih sedikit);
- kecepatan setiap koneksi;
- berapa koneksi yang harus dibuka kembali setelah terputus (`no reconnects` jika tidak ada).

Kecepatan dan sisa waktu dihitung dari dua puluh detik terakhir seluruh tugas, dengan kedua aliran yang digabungkan ikut dihitung. Koneksi yang tetap terbuka tetapi tidak membawa apa pun akan terdeteksi: setelah 30 detik tanpa satu byte pun, unduhan dimulai lagi dari potongan yang sudah ada.

![Tab downloads pada halaman pengaturan dengan tema amber: unduhan bersamaan, connections per download dengan pilihan 4, dan sakelar sampul](docs/settings-mt.png)

### Unduhan yang tetap berhasil meski koneksi buruk

- yt-dlp menghubungkan kembali aliran yang terputus sampai 20 kali, dengan jeda 1 hingga 10 detik di antara percobaan (`reconnecting (3/20): connection reset`). Jika pada akhirnya ia menyerah, ytd menjalankannya lagi dari berkas-berkas parsial (**retrying**, dengan alasan dan waktu percobaan berikutnya). Tugas hanya dianggap gagal setelah tujuh percobaan berturut-turut tanpa satu byte pun.
- Halaman video dibaca lagi setelah koneksi terputus (2, 4, dan 8 detik), bukan langsung gagal.
- Video yang datang dalam fragmen tidak pernah disimpan dengan satu fragmen hilang.
- **pause** dan **stop** tetap bekerja selama menunggu, dan CLI juga demikian.

### Bahasa trek suara

Sebuah video dapat menawarkan suaranya dalam beberapa bahasa, dan sebelumnya tidak ada yang menunjukkan mana yang mana. Sekarang setiap aliran yang membawa suara diakhiri dengan bahasanya (`130 kbps · m4a · mp4a · German · 8.96 MB`) dalam daftar pilihan, dalam pertanyaan interaktif, dan di `ytd formats`; kartu menuliskan dalam bahasa apa suara itu tersedia (`audio: American English (original) · French · German · …`); pada video yang memiliki sulih suara, trek aslinya ditempatkan lebih dulu; baris di antrean juga menyebutkannya (`MP3 · English`). Trek yang dipilih diminta berdasarkan bahasanya saat unduhan dimulai, karena yt-dlp memberi nomor baru pada trek-trek video seperti itu setiap kali membaca halamannya.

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

![Pilihan audio pada kartu, dalam keadaan terbuka: enam aliran film itu, masing-masing diakhiri dengan bahasanya](docs/audio-mt.png)

### Hal-hal kecil

- Nama berkas mempertahankan huruf-huruf dari semua bahasa.
- Chromium yang dipasang sebagai snap (milik Ubuntu) dapat dipakai untuk masuk ke YouTube.
- Readme ini menjelaskan cara menjalankan GUI pada distribusi Linux yang lebih lama.

## GUI yang dapat Anda atur

Semua ini ada di halaman pengaturan (ikon roda gigi di kanan atas) atau di kartu pratinjau:

- **appearance:** salah satu dari lima tema warna (merah, hijau, amber, biru, violet), dan pada macOS seberapa kuat warna tema membekas pada jendela yang buram.
- **downloads:** berapa unduhan yang berjalan bersamaan (1 hingga 4), **connections per download** (1, 2, 4, 8, atau 16), dan apakah berkas mendapatkan sampul, tag, serta bab.
- **setiap unduhan:** folder; MP4, MP3, hanya video, atau satu berkas; kualitas dan bahasa setiap aliran; nama berkas; serta pemotongan.
- **YouTube sign-in:** akun browser mana yang dipakai saat YouTube meminta Anda mengonfirmasi bahwa Anda bukan bot, atau sebuah berkas cookies.txt.
- **updates:** versi alat-alat dan **update tools** (build ini tidak memperbarui dirinya sendiri).

Antrean dapat dicari, dan setiap barisnya dapat dijeda, dilanjutkan, dihentikan, dibuka, atau dihapus; daftarnya tetap tersimpan ketika program dijalankan lagi.

![ytd-gui-mt dengan tema amber: pratinjau Big Buck Bunny dengan pilihan video dan audio, setiap aliran diakhiri dengan bahasanya, serta antrean tempat video film itu diambil melalui empat koneksi di atas dua baris yang sudah selesai](docs/gui-mt.png)

Tangkapan layar memakai film terbuka Blender Studio (Creative Commons).

## Mendapatkan fork ini

**Linux, x86_64.** [Rilis terbaru](https://github.com/PurrSir/ytd-mt/releases/latest) berisi program-program hasil kompilasi:

| Berkas | Keterangan |
|---|---|
| `ytd-mt_4.1.12-mt_amd64.deb` | kedua program dan satu entri menu, untuk Debian dan Ubuntu: `sudo apt install ./ytd-mt_4.1.12-mt_amd64.deb` sekaligus memasang pustaka yang dibutuhkan GUI |
| `ytd-mt-4.1.12-mt-linux-x86_64.tar.gz` | kedua program yang sama, entri menu, dan `install.sh` yang menyalin semuanya ke `~/.local` untuk Anda, untuk distribusi lain apa pun |
| `ytd-mt`, `ytd-gui-mt` | program-programnya satu per satu |
| `SHA256SUMS` | checksum dari semua berkas di atas |

**Di mana program ini berjalan.** Linux pada x86_64 dengan glibc 2.35 atau lebih baru (CLI saja sudah cukup dengan 2.34): Ubuntu 22.04 dan yang lebih baru, Linux Mint 21 dan yang lebih baru, Debian 12 dan yang lebih baru, Fedora 36 dan yang lebih baru, serta distribusi rolling. Program ini tidak berjalan pada Ubuntu 20.04, Debian 11, RHEL 8 atau apa pun yang lebih lama, pada mesin 32-bit dan ARM, pada Alpine, macOS, atau Windows. Build ini dibuat dan diuji pada Ubuntu 24.04, dan CLI juga pernah dijalankan dengan libc dari Ubuntu 22.04. Pada glibc yang lebih lama dari 2.39, sistem mencetak satu baris tentang versi lemah `GLIBC_2.39` yang tidak ditemukan setiap kali program dimulai; hal ini tidak berbahaya. GUI membutuhkan OpenGL dan beberapa pustaka X (`libgl1`, `libegl1`, `libx11-6`, `libx11-xcb1`, `libxi6`, `libxcursor1`, `libxrender1`, `libxkbcommon0`, `libxkbcommon-x11-0`, `libwayland-client0`, `libwayland-egl1`), yang dimiliki setiap desktop.

Paket-paket ini hanya berisi kedua program tersebut: saat pertama dijalankan, ytd-mt sendiri yang mengunduh yt-dlp, ffmpeg, deno, dan aria2c, masing-masing diperiksa terhadap checksum dari penerbitnya, seperti halnya program asli.

**Sistem lain, atau distribusi yang lebih lama:** bangun dari sumber (Rust 1.85 atau lebih baru; pada Linux GUI membutuhkan GTK 3, lihat [Bangun dari sumber](#bangun-dari-sumber)):

```bash
git clone --branch multi-thread https://github.com/PurrSir/ytd-mt.git
cd ytd-mt
cargo build --release --locked --bin ytd-mt
cargo build --release --locked --features gui --bin ytd-gui-mt
```

Program hasilnya adalah `target/release/ytd-mt` dan `target/release/ytd-gui-mt`. Keduanya tidak pernah memperbarui dirinya sendiri (pembaruan akan menggantinya dengan ytd biasa), dan keduanya berbagi pengaturan, cookie, serta antrean dengan ytd biasa, jadi jangan jalankan keduanya bersamaan. Di bawah ini, baca `ytd` sebagai `ytd-mt` dan `ytd-gui` sebagai `ytd-gui-mt`.

Cabang-cabang fork ini: `multi-thread` adalah build ini; `fixes` adalah program asli dengan nama aslinya sendiri, ditambah apa yang dijelaskan di bagian [Unduhan yang tetap berhasil meski koneksi buruk](#unduhan-yang-tetap-berhasil-meski-koneksi-buruk) dan [Hal-hal kecil](#hal-hal-kecil); `main` mengikuti versi asli.

## Readme asli

| Platform&nbsp;/&nbsp;sistem | Cara mendapatkan | Catatan |
|---|---|---|
| <img src="docs/os-windows.svg" alt="Windows" width="22" height="22" align="absmiddle">&nbsp;**[Windows](#windows)** | [Rilis](https://github.com/danted4/ytd/releases/latest): `ytd-gui-x86_64-pc-windows-msvc.exe` (GUI), `ytd-x86_64-pc-windows-msvc.exe` (CLI) | Windows 10/11, x64 |
| <img src="docs/os-macos.svg" alt="macOS" width="22" height="22" align="absmiddle">&nbsp;**[macOS](#macos)** | [Rilis](https://github.com/danted4/ytd/releases/latest): `ytd-gui-<arch>-apple-darwin.app.zip` (GUI), `ytd-<arch>-apple-darwin` (CLI); `aarch64` atau `x86_64` | Apple silicon dan Intel |
| <img src="docs/os-linux.svg" alt="Linux" width="22" height="22" align="absmiddle">&nbsp;**[Linux](#linux)** | [Rilis](https://github.com/danted4/ytd/releases/latest): `ytd-gui-x86_64-unknown-linux-gnu` (GUI), `ytd-x86_64-unknown-linux-gnu` (CLI) | x64; GUI membutuhkan GTK&nbsp;3 |

**ytd gui**

![ytd gui dengan tema violet: kotak tautan yang kosong dengan tombol tempelnya dan folder unduhan di bagian atas, pratinjau video dengan pilihan format, serta antrean dengan satu unduhan yang sedang berjalan dan satu yang sudah selesai](docs/gui-4.1.12.png)

<table>
   <tr>
   <th>
      antrean (tema phosphor)
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/queue-4.1.0.png" alt="Antrean dengan tema phosphor hijau bersama kotak pencarian: satu unduhan dijeda dan tiga sudah selesai">
   </td>
   </tr>
   <tr>
   <th>
      pengaturan (tema violet)
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/settings-4.1.0.png" alt="Halaman pengaturan dengan tema violet: tab untuk appearance, downloads, YouTube sign-in, dan updates, dengan tema-tema warna dan rona jendela macOS">
   </td>
   </tr>
   <tr>
   <th>
      youtube sign-in (ketika YouTube meminta Anda mengonfirmasi bahwa Anda bukan bot)
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/signin-4.1.0.png" alt="Kartu YouTube sign-in yang mencantumkan browser-browser yang ditemukan di komputer dan impor cookies.txt">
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

Tangkapan layar memakai film terbuka Blender Studio (Creative Commons).

## Prasyarat

- **Tidak ada yang perlu dipasang.** Saat pertama dijalankan, ytd mengunduh yt-dlp, ffmpeg, dan deno (runtime JavaScript yang dipakai yt-dlp untuk YouTube) ke foldernya sendiri. Setiap berkas diperiksa terhadap checksum SHA-256 dari penerbitnya.
- **ffmpeg selalu milik ytd sendiri:** ytd memasang ffmpeg-nya sendiri walaupun sudah ada yang terpasang (di PATH, atau dari `brew install ffmpeg`), sehingga setiap komputer menggabungkan dan memotong dengan build yang sama. Di macOS, ffmpeg itu berasal dari build statis milik ytd ([danted4/ffmpeg-macos](https://github.com/danted4/ffmpeg-macos), GPL); di Windows dan Linux dari rilis `latest` yang terus bergulir milik [FFmpeg-Builds/FFmpeg-Builds](https://github.com/FFmpeg-Builds/FFmpeg-Builds) (dahulu BtbN/FFmpeg-Builds). ffmpeg yang sudah terpasang hanya dipakai sampai ffmpeg milik ytd terpasang, atau selama pemasangan itu gagal (misalnya saat luring), dan ytd memberi tahu hal itu.

## Windows

1. Buka [rilis terbaru](https://github.com/danted4/ytd/releases/latest).
2. Unduh GUI dan/atau CLI:
   - GUI: `ytd-gui-x86_64-pc-windows-msvc.exe`
   - CLI: `ytd-x86_64-pc-windows-msvc.exe`
3. Klik dua kali `.exe` milik GUI, atau jalankan CLI dari PowerShell atau Command Prompt.

> [!IMPORTANT]
> Windows SmartScreen sering menampilkan **Windows protected your PC**, karena build-build ini tidak ditandatangani secara digital. Berkas `.exe` itu tidak gagal; SmartScreen-lah yang menghentikannya.
>
> | ⚠️ | Lakukan ini atau aplikasinya **tidak akan pernah dimulai** |
> |---:|:---|
> | 1️⃣ | Klik **More info** |
> | 2️⃣ | Klik **Run anyway** |

Jika Explorer masih memblokir berkasnya: klik kanan berkas itu → **Properties** → centang **Unblock** → **OK**, lalu jalankan lagi.

## macOS

1. Buka [rilis terbaru](https://github.com/danted4/ytd/releases/latest) dan unduh berkas untuk Mac Anda (Apple silicon `aarch64`, Intel `x86_64`):
   - GUI: `ytd-gui-<arch>-apple-darwin.app.zip`, atau biner polos `ytd-gui-<arch>-apple-darwin`
   - CLI: `ytd-<arch>-apple-darwin`
2. **GUI:** klik dua kali `.app.zip` untuk mengekstrak **`ytd.app`** dan seret ke **Applications**. Build ini tidak ditandatangani, jadi hapus penanda karantina yang diberikan pada unduhan dari GitHub:

   ```bash
   xattr -dr com.apple.quarantine /Applications/ytd.app
   open /Applications/ytd.app
   ```

   Jika macOS masih memblokirnya ("Apple cannot check it for malicious software"): klik kanan **ytd** → **Open** → **Open**, atau buka **System Settings → Privacy & Security** → **Open Anyway**.

3. **CLI** (atau biner polos GUI):

   ```bash
   chmod +x ytd-aarch64-apple-darwin
   xattr -d com.apple.quarantine ytd-aarch64-apple-darwin
   ./ytd-aarch64-apple-darwin
   ```

Dengan pembaruan otomatis yang aktif, `ytd.app` memperbarui dirinya sendiri di tempat mulai dari versi 4.1.2 (ia mengganti binernya, mencantumkan versi baru, dan menandatangani aplikasi lagi). Versi hingga 4.1.1 hanya mengumumkan versi baru: pasang 4.1.2 secara manual satu kali. Pindahkan `ytd.app` ke Applications terlebih dahulu: aplikasi yang dijalankan dari Downloads (atau dari folder yang tidak dapat Anda tulisi) hanya mengumumkan pembaruan.

## Linux

1. Buka [rilis terbaru](https://github.com/danted4/ytd/releases/latest).
2. Unduh GUI dan/atau CLI:
   - GUI: `ytd-gui-x86_64-unknown-linux-gnu`
   - CLI: `ytd-x86_64-unknown-linux-gnu`
3. Jadikan keduanya dapat dieksekusi:

   ```bash
   chmod +x ytd-gui-x86_64-unknown-linux-gnu ytd-x86_64-unknown-linux-gnu
   ```

4. **Hanya GUI:** pasang GTK 3 dan pustaka-pustaka xcb. Pada Debian/Ubuntu:

   ```bash
   sudo apt install libgtk-3-0 libxkbcommon0 libxcb-render0 libxcb-shape0 libxcb-xfixes0
   ```

   CLI tidak membutuhkan semua itu.

5. Jalankan `./ytd-gui-x86_64-unknown-linux-gnu` atau `./ytd-x86_64-unknown-linux-gnu`.

### Checksum

`SHA256SUMS` di setiap rilis mencantumkan checksum setiap berkas. Rust tidak dibutuhkan untuk menjalankan ytd; cara membangun dari sumber ada di bagian [Bangun dari sumber](#bangun-dari-sumber).

## GUI

1. Tempel tautan video dan tekan Enter (atau klik **fetch**). Atau klik ikon papan klip di ujung kotak tautan yang kosong: ia menempelkan tautan pertama yang ditemukannya di yang Anda salin, lalu langsung mengambilnya.
2. Periksa pratinjau: gambar mini, judul, kanal, durasi, dan tautan (klik untuk menyalin). Tautan berpindah dari kotak ke pratinjau, sehingga kotaknya kosong untuk tautan berikutnya.
3. Pilih apa yang akan diunduh:
   - **MP4**: video dan audio yang digabungkan menjadi satu berkas mp4 (disarankan)
   - **MP3**: hanya audio, dikonversi ke mp3
   - **VIDEO**: hanya video, tanpa audio
   - **FILE**: satu aliran yang sudah memuat keduanya (sering kali kualitasnya lebih rendah)

   Berkas mendapatkan sampul, judul, kanal, tanggal, tautan, dan bab dari video, sehingga pemutar musik dan video dapat menampilkannya. Sampul hanya dimasukkan ke MP4 dan MP3 (webm tidak dapat memuatnya), dan klip hasil pemotongan tidak mendapatkan bab. Matikan ini di pengaturan → **downloads**.
4. Pilih kualitasnya, ganti nama berkas jika mau, dan jika perlu atur waktu mulai/akhir pemotongan.

   Setiap aliran yang membawa suara menuliskan bahasanya di akhir barisnya (`130 kbps · m4a · mp4a · German · 8.96 MB`), dan di bawah judul kartu menuliskan dalam bahasa apa suara video itu tersedia (`audio: American English (original) · French · German · …`). Pada video yang memiliki sulih suara, trek aslinya ditempatkan lebih dulu dalam pilihan audio dan trek sulih suaranya menyusul, dan trek yang dipilih diminta berdasarkan bahasanya saat unduhan dimulai (yt-dlp memberi nomor baru pada trek-trek seperti itu setiap kali membaca halaman). Sebuah tugas menyimpan bahasanya untuk barisnya di antrean (`MP3 · English`), yang juga dikenali oleh pencarian. Jika hanya bahasa asli video yang diketahui, kartu menuliskan `language: …` sebagai gantinya.
5. Klik **add to queue**, atau **dismiss** untuk membuang pratinjau.

Jika Anda tidak memberi nama sendiri, berkas dinamai mengikuti judul video: setiap huruf dan angka dipertahankan, dalam bahasa apa pun (`Как заваривать чай — 60 секунд` menjadi `Как-заваривать-чай---60-секунд`), setiap karakter lain menjadi `-`, lalu tanggal dan waktu menyusul. Judul yang terlalu panjang untuk sebuah nama berkas dipotong di akhir sebuah huruf. Nama yang Anda ketik mempertahankan spasi dan tanda bacanya; hanya karakter yang tidak dapat ditampung oleh nama berkas pada sebagian sistem (`< > : " / \ | ? *`) yang menjadi `-`.

Segera setelah kotak berisi teks, ikon papan klip berubah menjadi **×**: ikon itu (atau Esc) mengosongkan kotak dan membatalkan tautan yang sedang dimuat atau yang gagal. Pratinjau yang sudah tampil tetap di sana sampai Anda menambahkannya, membuangnya, atau mengambil tautan lain yang berhasil dimuat.

Folder di bawah kotak tautan adalah tempat tujuan unduhan. Klik untuk memilih folder lain. Unduhan yang sudah ada di antrean tetap memakai foldernya.

Antrean:

- Antrean yang kosong menampilkan satu baris di tengah jendela.
- Unduhan berjalan paralel sampai batas yang ditetapkan di pengaturan (bawaan 2).
- **Ini adalah build multi-thread (`-mt`).** Setiap aliran diambil dengan aria2c melalui sejumlah koneksi yang disebutkan oleh pengaturan → downloads → **connections per download** (4 jika tidak diubah; 1 berarti pengunduh bawaan yt-dlp), setiap permintaan sekitar 4 MiB, sehingga koneksi yang terputus atau melambat hanya menahan potongannya sendiri sementara yang lain berjalan terus. Selama sebuah aliran dipecah, barisnya menampilkan peta berkas (satu kolom untuk beberapa potongan, menyala pada bagian yang sudah terunduh; berkas dimulai dari kiri), berapa koneksi yang sedang bekerja dari yang diizinkan pengaturan (`4 connections`, atau `1 of 4 connections` jika server memberikan lebih sedikit), kecepatan masing-masing jika ada beberapa, dan berapa yang harus dibuka kembali setelah terputus (`no reconnects` jika tidak ada). Kecepatan dan sisa waktu dihitung dari dua puluh detik terakhir seluruh tugas, dengan kedua aliran yang digabungkan ikut dihitung, dan ditampilkan sebagaimana adanya: sebagai perkiraan (`eta ~1 minute 52 seconds`). Koneksi yang tetap terbuka tetapi tidak membawa apa pun akan terdeteksi: setelah 30 detik tanpa satu byte pun, proses dimulai lagi dari potongan yang sudah ada, seperti setelah koneksi terputus. aria2c dipasang berdampingan dengan alat-alat lain saat pertama kali dipakai. Pemotongan tidak dipecah. Build ini tidak pernah memperbarui dirinya sendiri, dan berbagi pengaturan, cookie, serta antrean dengan ytd biasa: jangan jalankan keduanya bersamaan.
- Unduhan baru menampilkan **starting** dengan bilah yang bergeser selama yt-dlp membaca halaman video, lalu **downloading** dengan kemajuannya. Unduhan yang dipotong tidak memiliki ukuran sampai selesai, sehingga bilahnya terus bergeser. Jika audionya ternyata lebih pendek daripada videonya (YouTube dapat memutus koneksi selama ffmpeg mengenkode ulang pemotongan yang panjang), ytd mengganti namanya menjadi `"<name> (short audio)"` dan mengunduhnya sekali lagi. Berkas kedua yang terpotong dengan cara yang sama berarti audio asli videonya memang lebih pendek: berkas itu disimpan dan yang bertanda dihapus. Jika tidak, tugas gagal dengan alasan tersebut dan menyimpan berkas yang lebih panjang dengan nama bertanda itu, dan mencoba tugasnya lagi berarti mengunduhnya lagi. **merging** dan **converting** ditampilkan selama ffmpeg menyelesaikan berkas, lalu **embedding** selama sampul dan tag dimasukkan. Jika sampul tidak dapat ditambahkan, berkas disimpan tanpa sampul dan barisnya menampilkan **saved without cover**; jika tag tidak dapat ditambahkan, berkas disimpan polos (**saved without cover, tags or chapters**).
- **pause** menyimpan berkas parsial dan **resume** melanjutkannya. **stop** membatalkan unduhan dan menghapus berkas-berkas parsial.
- **Koneksi yang terus terputus akan ditunggu.** Ketika koneksi terputus, yt-dlp menghubungkan kembali dengan sendirinya: 20 percobaan, dengan jeda 1 hingga 10 detik di antara percobaan, dan barisnya menampilkan **reconnecting (3/20): connection reset**. Jika pada akhirnya ia menyerah, tugas menampilkan **retrying** dengan alasan dan waktu percobaan berikutnya (5 detik, lalu 10, 20, 40, 60, dan 60), dan yt-dlp dijalankan lagi dari berkas-berkas parsial. Percobaan yang berhasil membawa byte tambahan memulai kembali hitungan jeda tersebut, sehingga koneksi yang terputus setiap beberapa menit pun tetap bisa selesai. Tugas hanya gagal jika tujuh percobaan berturut-turut tidak membawa apa pun, dengan alasan dan lamanya mencoba. **pause** dan **stop** tetap bekerja selama menunggu. Kegagalan pada video itu sendiri (pribadi, dihapus, formatnya tidak ada) tidak dicoba lagi. Pembacaan halaman tautan juga dicoba lagi dengan cara yang sama (setelah 2, 4, dan 8 detik) ketika koneksi terputus.

Video yang datang dalam fragmen (HLS, DASH) tidak pernah disimpan dengan satu fragmen hilang: jika suatu fragmen tidak dapat diunduh, tugas gagal dan dimulai lagi dari fragmen itu, alih-alih yt-dlp melewatinya dan menyelesaikan berkas tanpa fragmen tersebut.
- **search** menyaring daftar berdasarkan judul, tautan, folder, jenis, tanggal, atau status. Esc mengosongkannya.
- Klik judul untuk membuka foldernya. Daftar tetap tersimpan ketika program dijalankan lagi.

Bilah atas:

- Judulnya adalah **ytd**, lalu versi dan **by danted4**: **ytd** kembali ke unduhan, versi membuka rilisnya di GitHub, dan **danted4** membuka profil GitHub pembuatnya.
- Tanda centang berarti alat-alat sudah siap.
- **auto-update** (nonaktif secara bawaan) menjaga ytd dan alat-alatnya tetap mutakhir dari GitHub Releases. Versi baru diunduh dengan toast kemajuan, lalu sebuah spanduk menawarkan **restart now** (unduhan yang sedang berjalan dijeda dan kembali dalam keadaan dijeda; pada macOS aplikasi dimulai ulang di tempat, tetap mempertahankan ikonnya di Dock) atau **later** (ia baru berjalan saat program dimulai berikutnya).
- Ikon roda gigi membuka halaman pengaturan. Pengaturan memiliki empat tab:
  - **appearance**: tema warna, dan pada macOS **window tint** (seberapa kuat warna tema membekas pada jendela yang buram; terkunci pada 100% dalam mode layar penuh)
  - **downloads**: unduhan bersamaan, dan **add cover, tags and chapters** (aktif secara bawaan)
  - **YouTube sign-in**: lihat di bawah
  - **updates**: pembaruan otomatis, versi alat, **update tools**, dan **open tools folder**. **update tools** bertanya ke GitHub saat Anda menekannya dan hanya mengunduh alat yang hilang (ffprobe yang hilang juga dihitung) atau tertinggal dari rilis terbarunya; jika tidak ada, ia memberi tahu bahwa semuanya sudah mutakhir. Di Windows dan Linux, ffmpeg dianggap tertinggal begitu build-nya berumur 30 hari, karena penerbitnya merilis build baru setiap hari. Untuk memperbaiki alat yang rusak, hapus alat itu di **open tools folder** lalu tekan **update tools**, atau jalankan `ytd tools update --force`.
- Bilah tipis di sepanjang bagian bawah menghubungkan ke **GitHub** (halaman issues, untuk melaporkan masalah) dan server **Discord** milik ytd (undangan yang dapat dipakai siapa saja untuk bergabung, untuk membicarakannya). Toast muncul di atasnya.

Pada macOS jendelanya berupa kaca buram, seperti pada torrenter. Di Windows dan Linux jendelanya tetap tidak tembus pandang.

### "Sign in to confirm you're not a bot"

YouTube kadang meminta sebuah komputer membuktikan bahwa ia bukan bot, terutama setelah banyak mengunduh. Saat itu ytd menampilkan **YouTube wants a signed-in browser**, yang mencantumkan browser-browser yang terpasang di komputer Anda:

- Pilih browser yang Anda pakai untuk YouTube. ytd membaca cookie YouTube browser itu dari profilnya di disk (tidak ada jendela browser yang dibuka) dan mengirimkannya hanya ke YouTube: tautan ke situs lain tidak pernah menerimanya.
- Setiap pilihan diuji sebelum disimpan. Jika gagal, ytd memberi tahu alasannya dan apa yang harus dilakukan berikutnya (misalnya: tutup browser, atau browser itu mengenkripsi cookie-nya).
- **import cookies.txt…** bekerja dengan browser apa pun: ekspor cookie youtube.com dalam format Netscape (cookies.txt) dengan ekstensi browser cookies.txt, lalu pilih berkasnya.
- Ubah, atau hentikan pemakaiannya, di pengaturan → **YouTube sign-in**.

Browser yang didukung: Firefox, Chrome, Edge, Brave, Opera, Vivaldi, Chromium, Safari, dan Whale. Yang diminta tiap sistem operasi:

- **macOS:** Chrome, Edge, Brave, dan browser berbasis Chromium lainnya menyimpan kunci cookie mereka di keychain, jadi macOS meminta kata sandi masuk Anda saat pertama kali ytd membacanya. Pilih **Always Allow**. Dengan **Allow**, ia bertanya lagi untuk setiap video, karena setiap pengambilan tautan dan setiap unduhan membaca cookie itu lagi. Cookie Safari membutuhkan Full Disk Access untuk ytd (System Settings → Privacy & Security). Firefox tidak meminta apa pun.
- **Windows:** Chrome dan browser berbasis Chromium lainnya mengunci berkas cookie mereka selama berjalan (sebagian tetap berjalan di baki sistem setelah jendelanya ditutup), dan versi-versi terbaru mengenkripsi cookie mereka sehingga hanya browser itu sendiri yang dapat membacanya. Menutup browser mengatasi kuncian itu, tetapi tidak enkripsinya. Firefox atau berkas cookies.txt dapat dipakai.
- **Linux:** Browser berbasis Chromium menyimpan kuncinya di keyring desktop (GNOME Keyring atau KWallet), yang mungkin meminta untuk dibuka. Chromium yang dipasang sebagai snap (milik Ubuntu) menyimpan profil-profilnya di bawah `~/snap`, dan ytd memberi tahu yt-dlp letaknya.

Hasil ekspor cookies.txt berhenti berfungsi begitu browser yang mengekspornya memperbarui cookie sesi, yang sering dilakukan YouTube. Agar bertahan lama, eksporlah dari sesi yang tidak dipakai untuk hal lain: buka jendela pribadi, masuk ke YouTube, buka `youtube.com/robots.txt`, ekspor cookie, lalu tutup jendela pribadi tanpa keluar dari akun.

## CLI

```text
ytd                      pertanyaan interaktif (URL, jenis, kualitas, nama, pemotongan)
ytd get <url> [options]  unduh tanpa pertanyaan
ytd formats <url>        daftar format yang ditawarkan sebuah video, masing-masing dengan bahasanya
ytd tools [status|install|update [--force]]
ytd cookies [status|browser <name>|file <path>|off]
```

`ytd tools update` hanya mengunduh alat yang tertinggal dari rilis terbarunya; `--force` memasang ulang semuanya.

Setiap perintah lebih dulu memasang alat apa pun yang belum dimiliki ytd, termasuk ffmpeg milik ytd sendiri. Selama pemasangan itu tidak dapat berjalan (luring, atau GitHub diblokir), setiap perintah mencobanya lagi dan menunggu sampai koneksi kehabisan waktu sebelum melanjutkan dengan ffmpeg yang sudah terpasang, disertai peringatan.

`ytd cookies browser firefox` (atau `file cookies.txt`) menguji apakah browser itu dapat dipakai untuk masuk ke YouTube dan, jika berhasil, memakainya sejak saat itu. Untuk satu kali proses, tambahkan `--cookies-from <browser>` atau `--cookies <file>` ke perintah apa pun.

Opsi `ytd get`:

| Opsi | Arti |
|---|---|
| `--kind merged\|audio\|video\|single` | apa yang diunduh (bawaan `merged`) |
| `--video <id\|1080p\|best>` | aliran video (bawaan: terbaik) |
| `--audio <id\|best>` | aliran audio (bawaan: terbaik; pada video yang memiliki sulih suara, trek aslinya) |
| `--name <file>` | nama keluaran, ekstensi boleh tidak ditulis; tanpa opsi ini berkas dinamai mengikuti judul video, seperti di GUI |
| `--start <t>` `--end <t>` | pemotongan, misalnya `3`, `3:00`, atau `1:02:03` |
| `--dir <folder>` | tempat menyimpan |
| `--connections <N>` | koneksi per aliran untuk proses ini (1: pengunduh bawaan yt-dlp; bawaan: mengikuti pengaturan) |
| `--no-embed` | tanpa sampul, tag, atau bab untuk proses ini (bawaannya mengikuti pengaturan **add cover, tags and chapters** di GUI; berlaku untuk semua perintah) |

Contoh: `ytd get https://www.youtube.com/watch?v=jNQXAC9IVRw --kind audio --start 3 --end 0:10`

Ctrl-C membatalkan unduhan dan menghapus berkas-berkas parsialnya.

Pada koneksi yang terus terputus, unduhan dijalankan lagi dari berkas-berkas parsialnya, seperti di GUI (lihat **Koneksi yang terus terputus akan ditunggu** di atas), dan halaman video dibaca lagi setelah 2, 4, dan 8 detik.

## Lokasi berbagai hal

- **Unduhan:** `Downloads/ytd`, atau `Downloads/ytd-downloads` jika sudah ada berkas bernama `ytd` (misalnya CLI) di sana. Ubah dengan folder di bawah kotak tautan, atau `--dir` di CLI.
- **Unduhan yang belum selesai:** setiap unduhan menyimpan berkas-berkas parsialnya di folder sendiri di bawah `.ytd-parts` di dalam folder unduhan. Menghentikan atau menghapus unduhan hanya menghapus folder itu; berkas yang sudah selesai tidak pernah disentuh.
- **Pengaturan, daftar tugas, dan alat:**
  - Windows: `%APPDATA%\ytd`
  - macOS: `~/Library/Application Support/ytd`
  - Linux: `~/.config/ytd`

## Bangun dari sumber

Membutuhkan Rust 1.85 atau lebih baru.

```bash
cargo run                                  # CLI (ytd-mt di cabang ini)
cargo run --features gui --bin ytd-gui-mt  # GUI
cargo test --all-features
```

Di Linux, GUI membutuhkan `libgtk-3-dev libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev`.

Berkas-berkas rilis untuk Linux dibangun pada Ubuntu versi terbaru dan membutuhkan glibc yang baru: GUI membutuhkan 2.43 atau lebih baru, sehingga pada distribusi yang lebih lama seperti Ubuntu 24.04 (glibc 2.39) ia tidak dapat dimulai (`version 'GLIBC_2.43' not found`). Bangun dari sumber di sana; hasilnya lalu terhubung dengan glibc milik komputer itu sendiri.

## Penggunaan yang bertanggung jawab

ytd adalah alat serbaguna yang dibangun di atas yt-dlp. Unduh hanya apa yang berhak Anda unduh: unggahan Anda sendiri, video dengan lisensi yang mengizinkannya (seperti Creative Commons), atau konten yang pemegang haknya mengizinkan Anda untuk menyimpannya.

- Menyimpan video untuk ditonton sendiri secara luring tetap dapat melanggar ketentuan sebuah situs. Ketentuan YouTube, misalnya, hanya mengizinkan unduhan di tempat YouTube menyediakan tombol atau tautan unduh. Hukum hak cipta juga berbeda-beda antarnegara, jadi periksalah apa yang berlaku di tempat Anda tinggal.
- Jangan gunakan ytd untuk menyebarkan ulang, mengunggah ulang, atau menjual konten orang lain, atau untuk mengakali paywall. ytd tidak mendekripsi media yang dilindungi DRM.
- Fitur YouTube sign-in mengirimkan cookie YouTube dari browser Anda sendiri, sehingga unduhan dilakukan sebagai akun Anda dan ketentuan YouTube berlaku untuk akun itu.

ytd tidak berafiliasi dengan YouTube, Google, yt-dlp, FFmpeg, atau Deno. Program ini disediakan apa adanya, tanpa jaminan, dan para pembuatnya tidak bertanggung jawab atas penggunaannya; lihat [lisensi](LICENSE).

## Lisensi

[ISC](LICENSE)

## Riwayat bintang

[![Grafik riwayat bintang](https://api.star-history.com/svg?repos=danted4/ytd&type=Date)](https://star-history.com/#danted4/ytd&Date)
