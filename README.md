# Panduan Struktur Berkas Simulasi Nelder-Mead (Web GUI & Rust TUI)

Dokumen ini memuat arsitektur dan peta struktur berkas untuk kedua versi simulasi Nelder-Mead:
1. **Versi Web GUI (`simulasi-nelder-mead/`)**: Antarmuka interaktif bertema retro Windows XP dengan animasi kanvas 2D dan WebGL 3D.
2. **Versi Native TUI (`nelder-mead-tui/`)**: Aplikasi terminal native berkecepatan tinggi dalam bahasa Rust yang mendukung komputasi paralel multithreading (Rayon), optimasi hingga 100 dimensi ($D \le 100$), dan rendering sub-piksel TrueColor padat bergaya *dcat*.

---

## 📁 Pohon Direktori Lengkap

```text
Catatan_Amri/
├── STRUKTUR_SIMULASI_NELDER_MEAD.md        # Panduan dokumentasi proyek (berkas ini)
│
├── simulasi-nelder-mead/                   # PROYEK 1: Web GUI (HTML, CSS, JS, Three.js)
│   ├── index.html                          # Entry point utama (dapat langsung dibuka di browser)
│   ├── nelder-mead-rosenbrock.html         # Berkas alternatif (identik dengan index.html)
│   ├── anime.min.js                        # Pustaka animasi tweening lokal (offline)
│   ├── three.min.js                        # Pustaka 3D WebGL lokal (offline)
│   ├── css/
│   │   └── style.css                       # Desain retro Windows XP Luna & tata letak responsif
│   └── js/
│       ├── functions.js                    # Definisi 8 fungsi objektif benchmark matematika
│       ├── nelder-mead.js                  # Algoritma inti Nelder-Mead simplex & multi-start
│       ├── heatmap.js                      # Rendering peta kontur 2D, grid, scale bar & palet
│       ├── view3d.js                       # Rendering lanskap permukaan 3D & kontrol orbit
│       └── app.js                          # Pengendali utama, event handler, animasi & interaksi
│
└── nelder-mead-tui/                        # PROYEK 2: Native Rust TUI (Terminal User Interface)
    ├── Cargo.toml                          # Konfigurasi dependensi (Ratatui, Crossterm, Rayon, Rand)
    ├── Cargo.lock                          # Pinning versi pustaka Rust
    └── src/
        ├── optimizer.rs                    # Mesin komputasi Nelder-Mead D-dimensi & paralelisme Rayon
        ├── app.rs                          # UI Ratatui, rasterizer sub-piksel dcat 2D & 3D, chart, tabel
        └── main.rs                         # Event loop terminal, penangkap mouse drag/scroll & hotkey
```

---

## 🌐 Bagian 1: Proyek Web GUI (`simulasi-nelder-mead/`)

Semua berkas di folder ini dirancang untuk berjalan tanpa server web (bisa langsung dibuka dengan klik ganda berkas `index.html` via protokol `file:///`).

### 1. `index.html` & `nelder-mead-rosenbrock.html`
- **Fungsi**: Kerangka tata letak antarmuka desktop Windows XP.
- **Isi Utama**:
  - Kolom kiri: Kanvas kontur (`#heat`), overlay SVG (`#overlay`), legenda, serta panel bawah (**Riwayat Operasi** dan **Kandidat Multi-start**).
  - Kolom kanan: Panel kontrol fungsi objektif, tombol animasi, status metrik, kontrol kamera, dan tombol multi-start.
- **Kapan diedit**: Saat ingin mengubah teks label HTML, menambah tombol kontrol baru, atau mengubah urutan tata letak elemen antarmuka.

### 2. `css/style.css`
- **Fungsi**: Seluruh pengaturan gaya visual dan tata letak.
- **Komponen Utama**:
  - `.desktop`, `.taskbar`, `.start-btn`: Tampilan desktop Windows XP klasik.
  - `.window`, `.titlebar`: Jendela aplikasi bertema Luna dengan gradien biru.
  - `.left-col`, `.stage-wrap`: Wadah kanvas $525 \times 525$ piksel.
  - `.bottom-panels`, `.bottom-group`: Wadah dua panel di bawah peta kontur.
  - `.info-panel`, `button.xp`: Komponen dialog input dan tombol timbul bergaya XP.
- **Kapan diedit**: Saat ingin mengganti warna latar, ukuran jendela, font, gaya scrollbar, atau batas padding/margin.

### 3. `js/functions.js`
- **Fungsi**: Pustaka matematika fungsi objektif benchmark.
- **Struktur Tiap Fungsi**:
  ```javascript
  nama_fungsi: {
    name: "Nama Tampilan",
    formula: "f(x,y) = ...",
    f: (x, y) => { return ...; },      // Evaluasi nilai z matematika
    xMin: -2.0, xMax: 2.0,            // Batas domain sumbu X
    yMin: -2.0, yMax: 2.0,            // Batas domain sumbu Y
    start: [x0, y0],                  // Titik awal default
    optimum: [x_opt, y_opt],          // Koordinat global optimum
    drawValley: true/false,           // Gambar kurva lembah y=x^2 (Rosenbrock)
    zLog: true/false,                 // Gunakan skala logaritmik untuk 3D
    zScale: 0.5                       // Faktor pengali ketinggian di 3D
  }
  ```
- **Kapan diedit**: Saat ingin **menambah persamaan matematika baru** atau mengubah batas rentang nilai minimum/maksimum koordinat.

### 4. `js/nelder-mead.js`
- **Fungsi**: Algoritma murni optimasi numerik simplex.
- **Fungsi Utama**:
  - `runNMFromStart(f, start, maxIt)`: Menjalankan iterasi refleksi ($\alpha=1$), ekspansi ($\gamma=2$), kontraksi luar/dalam ($\rho=\pm 0.5$), dan penyusutan / shrink ($\sigma=0.5$).
  - `runMultiStart(f, domain, count, mode, customStart)`: Menyebarkan kandidat awal secara grid simetris (`'grid'`) atau acak merata (`'random'`).
  - `centroidOf(s)`, `toDisp(s)`, `maxEdge(s)`: Perhitungan geometri titik centroid, konversi format data, dan diameter simplex.
- **Kapan diedit**: Saat ingin mengubah koefisien refleksi/ekspansi, batas toleransi diameter konvergensi (`1e-7`), atau aturan penyusutan.

### 5. `js/heatmap.js`
- **Fungsi**: Mesin perender kanvas grafis 2D berkecepatan 60 FPS.
- **Fungsi Utama**:
  - `renderHeatmapTile(...)`: Menghitung peta kontur adaptif persentil logaritmik dengan margin bantalan (`margin = 1.35`).
  - `drawGrid(...)`: Menggambar garis grid koordinat adaptif beserta angka sumbu dengan garis tepi hitam berdaya baca tinggi.
  - `drawScaleBar(...)`: Menggambar indikator batang skala metrik dunia.
  - `drawValley(...)`: Menggambar kurva parabola lereng lembah $y=x^2$.
- **Kapan diedit**: Saat ingin menyetel palet warna kontur (`createPalette`), kerapatan kisi-kisi grid, atau format desimal angka koordinat.

### 6. `js/view3d.js`
- **Fungsi**: Mesin perender lanskap 3D berbasis Three.js (WebGL hardware accelerated).
- **Fungsi Utama**:
  - `buildSurface(cfg, f)`: Membuat jaring permukaan 3D (`PlaneGeometry`) berwarna gradasi ketinggian dinamis.
  - `update(...)`: Menempatkan simplex 3D dengan titik sudut bola **B** (hijau), **M** (kuning), **W** (merah), serta garis jejak centroid 3D di lereng gunung.
  - `initOrbitControls()`: Logika rotasi kamera 360° (drag mouse) dan zoom 3D (scroll mouse).
- **Kapan diedit**: Saat ingin memodifikasi tata cahaya 3D (`AmbientLight`/`DirectionalLight`), ukuran bola vertex, atau sudut putar default kamera 3D.

### 7. `js/app.js`
- **Fungsi**: Pengendali (*controller*) pusat seluruh aplikasi.
- **Fungsi Utama**:
  - Loop animasi langkah simultan semua kandidat (`goStep`).
  - Mode kamera otomatis vs manual dengan zoom tepat di kursor mouse (`zoomBy`).
  - Event listener drag & drop titik awal kandidat langsung di atas peta kontur.
  - Aliran log riwayat operasi gabungan maupun terfilter per-kandidat.
- **Kapan diedit**: Saat ingin menambahkan event tombol baru, mengubah logika perpindahan fokus kamera, atau mengatur durasi transisi langkah animasi.

---

## 🦀 Bagian 2: Proyek Native Rust TUI (`nelder-mead-tui/`)

Aplikasi mandiri berkecepatan tinggi tanpa ketergantungan pada browser web, menggunakan **Ratatui**, **Crossterm**, dan paralelisasi **Rayon**.

### 1. `Cargo.toml`
- **Fungsi**: Konfigurasi nama paket, dependensi crate, dan optimasi kompilasi.
- **Dependensi**:
  - `ratatui = "0.29"`: Library perender antarmuka teks terminal (TUI).
  - `crossterm = "0.28"`: Pengendali input keyboard, mouse capture, dan raw mode terminal.
  - `rayon = "1.12"`: Work-stealing thread pool untuk mengeksekusi ribuan kandidat secara paralel murni di seluruh core CPU.
  - `rand = "0.10"`: Generator angka acak seragam untuk inisialisasi koordinat.
- **Profil Rilis**: `opt-level = 3`, `lto = "thin"`, `codegen-units = 1` (mengaktifkan auto-vektorisasi SIMD penuh oleh LLVM).

### 2. `src/optimizer.rs`
- **Fungsi**: Mesin komputasi murni Nelder-Mead dalam dimensi arbitrer ($D = 2$ s/d $100$ dimensi).
- **Struktur Data**:
  - `ObjectiveFunction`: Enum 4 fungsi matematika benchmark multivariat (Rosenbrock, Sphere, Rastrigin, Ackley) dalam $D$-dimensi.
  - `NelderMeadConfig`: Konfigurator dimensi, jumlah kandidat $K$, batas iterasi, dan toleransi.
  - `CandidateResult`: Hasil akhir optimasi tiap kandidat beserta rekam jejak koordinat (`simplex_history`) dan kurva logaritmik konvergensi.
- **Keunggulan Teknis**: Menggunakan flat array kontigu tanpa alokasi memori heap di dalam *inner iteration loop* (zero allocation per step). Dilengkapi parameter adaptif Gao-Han (2012) untuk dimensi tinggi ($D > 10$).

### 3. `src/app.rs`
- **Fungsi**: Antarmuka TUI Ratatui dan mesin perender sub-piksel ala *dcat*.
- **Komponen Utama**:
  - `SurfaceRasterizer`: Mesin rasterisasi sub-piksel half-block (`▀`) dengan TrueColor 24-bit ANSI dan **Z-Buffer** (memastikan permukaan 3D padat, berbayang, dan tidak tembus pandang).
  - `draw_2d_contour`: Merender peta panas kontur beresolusi tinggi di terminal lengkap dengan huruf **B** (hijau), **M** (kuning), **W** (merah), dan fitur zoom kursor mouse.
  - `draw_3d_surface`: Merender lanskap 3D berbayang padat (*shaded relief*) dengan pencahayaan terarah, Z-buffer, dan kontrol orbit mouse 360°.
  - `draw_convergence_chart`: Grafik $\log_{10}(f)$ vs iterasi dengan karakter Braille.
  - `draw_input_modal`: Dialog pop-up modal untuk mengetik angka dimensi ($D$) dan kandidat ($K$) secara langsung.
  - `zoom_2d_at` & `pan_2d`: Perhitungan geometri zoom 2D berpusat tepat pada kursor mouse pengguna.

### 4. `src/main.rs`
- **Fungsi**: Entry point aplikasi terminal, penanganan sinyal raw mode, dan penangkap event interaktif.
- **Kontrol Input**:
  - Event mouse: Klik kiri + drag untuk memutar sudut 3D / geser 2D; scroll roda mouse untuk zoom in/out.
  - Tombol keyboard: Spasi (Play/Pause), `<` / `>` (Kecepatan animasi), `d` (Input manual dimensi), `k` (Input manual kandidat), `+` / `-` (Step $\pm 1$), `]` / `[` (Step kandidat $\pm 1$), `o` (Auto-orbit 360°), `Tab` / `1-5` (Ganti Tab).

---

## ⚡ Panduan Cepat: "Di Mana Saya Harus Mengubah Fitur...?"

| Hal yang Ingin Anda Ubah | Versi Web GUI (`simulasi-nelder-mead/`) | Versi Native Rust (`nelder-mead-tui/`) |
| :--- | :--- | :--- |
| **Menambah fungsi matematika baru** | Edit `js/functions.js` (tambah objek fungsi baru) | Edit `src/optimizer.rs` (tambah varian enum & rumus) |
| **Mengubah parameter Nelder-Mead ($\alpha, \gamma, \rho, \sigma$)** | Edit `js/nelder-mead.js` (`runNMFromStart`) | Edit `src/optimizer.rs` (`optimize_single`) |
| **Mengubah warna titik sudut B, M, W** | Edit `js/app.js` (`vFills` di `drawSimplex`) | Edit `src/app.rs` (`colormap_rgb` / teks penanda) |
| **Mengubah kecepatan animasi default** | Edit `js/app.js` (durasi default di `goStep`) | Edit `src/app.rs` (`anim_delay_ms` di `Default`) |
| **Mengubah batas zoom atau jangkauan kamera** | Edit `js/app.js` (`MIN_SCALE`, `MAX_SCALE`) | Edit `src/app.rs` (`zoom_2d_at` / `zoom_3d`) |
| **Mengubah warna & tema retro Windows XP** | Edit `css/style.css` | Ganti kode warna ANSI di `src/app.rs` |
| **Mengubah hotkey / tombol pintas** | Edit `js/app.js` (event listener) | Edit `src/main.rs` (`match key.code`) |

---

## 🚀 Perintah Kompilasi & Menjalankan

### Versi Web:
Cukup klik ganda berkas berikut di file manager komputer Anda:
```bash
xdg-open simulasi-nelder-mead/index.html
```

### Versi Rust TUI:
Jalankan biner rilis bawaan yang sudah terkompilasi:
```bash
cd nelder-mead-tui
./target/release/nelder-mead-tui
```

Jika Anda mengedit kode sumber di folder `src/`, lakukan kompilasi ulang dengan:
```bash
cargo build --release
```
Biner hasil kompilasi baru akan otomatis diperbarui di `target/release/nelder-mead-tui` (berukuran ringkas ~1,1 MB).
