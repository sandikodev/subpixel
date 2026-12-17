---
title: "09 — Taksonomi OS/Display & Peta Kata Kunci"
description: "Mengurai Linux/*BSD/Windows/macOS/Redox menjadi 5 keluarga protokol dengan kata kunci presisi."
section: "ecosystem"
order: 9
badge: "Taxonomy"
---

Dokumen ini menjawab pertanyaan mendasar bagi arsitek sistem dan komunitas: **mengapa ekosistem Linux, *BSD, Windows, macOS, dan Redox OS terlihat seperti kekacauan tak terbatas (`OS × Distro × Init × DM × DE × WM`), dan bagaimana benang merah taksonominya meruntuhkan ribuan kombinasi itu menjadi segelintir protokol yang dapat dideteksi otomatis tanpa konfigurasi manual?**

---

## 1. Koreksi Peta Kata Kunci: Memisahkan 7 Lapisan yang Sering Tercampur

Kebingungan umum terjadi karena istilah dari tujuh lapisan arsitektur yang berbeda sering disebut sejajar. Berikut penempatan kata kunci yang tepat dari **lapisan paling bawah (kernel/hardware)** hingga **lapisan agen**:

```text
[Lapisan 7] Agen & Engine (`subpixel-core`, `subpixel-mcp`)
            Mengkonsumsi 4 trait PAL: FrameSource, InputSink, WindowTreeSource?, SemanticTreeSource?
                ▲
[Lapisan 6] Sesi User & IPC Bus
            • XDG_RUNTIME_DIR, WAYLAND_DISPLAY / DISPLAY, DBUS_SESSION_BUS_ADDRESS
            • xdg-desktop-portal (ScreenCast, RemoteDesktop), PipeWire, AT-SPI2 (org.a11y.Bus)
                ▲
[Lapisan 5] Accessibility / Semantic & Toolkit Abstraction
            • OS APIs: AT-SPI2 (Unix), IUIAutomation (Windows), AXUIElement / NSAccessibility (macOS)
            • Cross-platform Rust bridge: AccessKit (accesskit_unix, accesskit_windows, accesskit_macos)
                ▲
[Lapisan 4] Display Server, Compositor, Desktop Environment (DE) & Window Manager (WM)
            • Protokol Wire: Wayland | X11 | Redox Schemes (orbital:, display:)
            • Engine Compositor: wlroots, Smithay, Aquamarine, Mutter, KWin, Xorg+picom, Orbital, DWM (Win), WindowServer (macOS)
            • DE: GNOME, KDE Plasma, COSMIC, XFCE, MATE, Cinnamon
            • WM: Sway, Hyprland, labwc, i3, bspwm, dwm (X11), Openbox, xfwm4, Marco, Muffin
                ▲
[Lapisan 3] Seat, Session & Display Manager (Greeter)
            • Seat/Session: PAM -> systemd-logind | elogind | seatd (diabstraksi oleh libseat) | ConsoleKit2
            • Display Manager: GDM, SDDM, LightDM, greetd, xenodm (hanya meluncurkan sesi lalu menyingkir)
                ▲
[Lapisan 2] Input & Device Plumbing
            • Kernel: evdev + /dev/uinput (Linux & FreeBSD evdev.ko) | wscons: wskbd/wsmouse/wsmux (OpenBSD/NetBSD) | ps2d/usbhidd/inputd (Redox)
            • Userspace Lib: libinput, libxkbcommon (keymap XKB)
                ▲
[Lapisan 1] Kernel Graphics & Display Drivers
            • Linux DRM/KMS (/dev/dri/card*, renderD*, GEM/TTM, DMA-BUF)
            • FreeBSD drm-kmod (LinuxKPI) | OpenBSD drm(4)/inteldrm(4) | NetBSD drm2 + wsdisplay/genfb
            • Redox OS microkernel + userspace daemons (vesad, virtio-gpud)
                ▲
[Lapisan 0] Distribusi & Init System (TIDAK menentukan protokol grafis!)
            • Distro: Arch, Debian, Ubuntu, Mint, RHEL/Fedora (hanya packaging & default)
            • Init (PID 1): systemd, OpenRC, runit, s6, BSD rc
```

### Mengapa Distro, Init System, dan Display Manager Tidak Membuat Kekacauan Protokol?
1. **Distribusi Linux (Ubuntu, Debian, RHEL, Mint, Arch):** Semuanya menjalankan ABI kernel DRM/KMS, Mesa, Wayland, X11, dan D-Bus yang sama. Perbedaannya hanya pada *packaging* dan pilihan *default* sesi (mis. Mint X11 vs Fedora Wayland)—tidak ada protokol grafis "khusus Ubuntu" atau "khusus RHEL".
2. **Init System (`systemd`, `OpenRC`, `runit`, BSD `rc`):** Mengelola PID 1 dan layanan boot. Ia hanya beririsan di lapisan *seat manager* (`systemd-logind` vs `elogind` vs `seatd`), yang sudah diabstraksikan oleh **`libseat`** di bawah compositor dan tidak terlihat oleh protokol layar/input `subpixel-mcp`.
3. **Display Manager (`LightDM`, `GDM`, `SDDM`, `greetd`, `xenodm`):** Hanya bertugas sebagai *greeter* + autentikasi PAM + peluncur sesi user. Begitu desktop aktif, DM keluar dari jalur data *rendering* dan *input*.

> **Catatan Disambiguasi Kata Kunci:** Jangan tertukar antara **`dwm`** (window manager X11 minimalis dari *suckless*) dengan **`DWM`** (*Desktop Window Manager*, `dwm.exe` yang merupakan compositor sistem di Windows).

---

## 2. Mengapa "Ribuan DE/WM & Porting Antar-OS" Tetap Runtuh Menjadi 5 Keluarga Protokol

Sekalipun ada komunitas yang mem-porting **Sway/`wlroots`** ke **FreeBSD** atau **OpenBSD**, atau memakai **`bspwm`**, **`i3`**, **`XFCE`**, maupun **Redox OS**, seluruh kombinasi tersebut runtuh ke **5 keluarga protokol** di balik PAL `subpixel-mcp`:

| Keluarga Protokol | Siapa Saja yang Masuk ke Sini? | `FrameSource` | `WindowTreeSource` *(Opsional)* | `InputSink` |
|---|---|---|---|---|
| **1. Wayland Direct (`wlroots` / `Smithay` / `Aquamarine`)** | Sway (Linux/FreeBSD/OpenBSD), Hyprland, labwc, Wayfire, COSMIC (`cosmic-comp`) | `ext-image-copy-capture-v1` → fallback `zwlr_screencopy_manager_v1` / `export-dmabuf` | `ext-foreign-toplevel-list-v1` / `zwlr_foreign_toplevel_manager_v1` / IPC | `zwlr_virtual_pointer_manager_v1` + `zwp_virtual_keyboard_manager_v1` (`xkbcommon`) |
| **2. Wayland Portal & Compositor Terintegrasi** | GNOME (`Mutter`), KDE Plasma (`KWin`), Cinnamon Wayland, serta fallback universal Wayland | `xdg-desktop-portal` (`ScreenCast`) + **`PipeWire`** (`SPA_META_VideoDamage`) | Private/terisolasi (atau `kde_plasma_window_management`), aman jika `None` | **`libei` / `reis`** (`liboeffis` / `ashpd` `RemoteDesktop` → `ConnectToEIS`) atau `/dev/uinput` |
| **3. X11 Unified** | **SEMUA** sesi X11 (`Xorg`/`Xenocara` ± `picom`, `i3`, `bspwm`, `dwm`, `Openbox`, `xfwm4`, `Marco`, `Muffin`) | **`XShmGetImage`** (`MIT-SHM`) + **`XDamage`** (+ `RANDR`) | **`EWMH`** (`_NET_CLIENT_LIST_STACKING`, `_NET_ACTIVE_WINDOW`) | **`XTest`** |
| **4. Redox OS Native (`Orbital`)** | Redox OS (`Orbital` + `vesad`/`virtio-gpud` + dukungan awal klien Wayland berbasis `Smithay` di dalam Orbital) | Scheme **`display:` / `orbital:`** (framebuffer linear) | Handle window `orbital:` (atau `None`) | **`inputd`** / synthetic scheme `orbital:` |
| **5. Non-Unix (`Windows` & `macOS`)** | Windows 10/11 (`DWM`) & macOS (`WindowServer` / Quartz) | **DXGI Desktop Duplication** (`GetFrameDirtyRects`) / **ScreenCaptureKit** (`IOSurface`) | Win32 `EnumWindows`+`DwmGetWindowAttribute` / `CGWindowListCopyWindowInfo` | Win32 **`SendInput`** / **`CGEventPost`** |

### Status Nyata Porting Wayland/`wlroots`/Sway di *BSD & Redox OS
- **FreeBSD:** `wlroots` & `sway` matang di Ports, didukung **`drm-kmod`** (`LinuxKPI`), **`evdev.ko`**, dan **`seatd`** (tanpa `systemd`).
- **OpenBSD:** `wlroots` & `sway` tersedia di Ports, berjalan di atas **`drm(4)`/`inteldrm(4)`** dan lapisan translasi **`wscons`** (`wskbd`/`wsmouse`/`wsmux`) + **`Xenocara`** untuk X11.
- **NetBSD:** `wlroots` & `sway` masih eksperimental di `pkgsrc` (`drm2` + `wscons`); `Xorg` (`DRM/KMS` atau `wsfb`) masih menjadi jalur paling stabil.
- **Redox OS:** `wlroots`/Sway **tidak** di-port ke Redox OS (tidak ada DRM/KMS/`libinput`/`seatd`), melainkan memakai **`Orbital`** (native Rust). Menariknya, Orbital baru-baru ini juga menambahkan dukungan awal klien **Wayland langsung di dalam Orbital** (memanfaatkan modul **`Smithay`**), sementara interface aksesibilitas & input sintetis tingkat agent masih berupa peluang kontribusi hulu.

---

## 3. Enam Garis Batas Sesi yang Wajib Dipahami Agen User-Space

Meskipun distro dan init tidak mengubah protokol layar, ada **6 batas sistem** yang sering membuat agen *computer use* gagal diam-diam:

1. **Eksklusivitas `DRM Master`:** Hanya compositor (`Sway`/`Mutter`/`Xorg`) yang boleh memegang *DRM master* pada `/dev/dri/card*`. Agen user-space wajib lewat API compositor/portal, bukan merampas `/dev/dri/card*` langsung.
2. **VT Switch & Lockscreen (`PauseDevice`):** Saat user pindah TTY (`Ctrl+Alt+F2`) atau mengunci layar, `logind`/`seatd` mencabut akses FD DRM & input compositor sehingga capture membeku.
3. **Sesi SSH / Cron / Root Service (`Remote=true`):** Proses yang diluncurkan dari SSH atau `systemd` system service tidak punya `XDG_RUNTIME_DIR`, `WAYLAND_DISPLAY`, `DISPLAY`, dan `DBUS_SESSION_BUS_ADDRESS` milik sesi desktop aktif.
4. **System D-Bus vs User Session D-Bus:** `logind` hidup di *system bus*, sedangkan **`AT-SPI2`** (`org.a11y.Bus`) dan **`xdg-desktop-portal`** hidup di *user session bus*. Menjalankan agen sebagai `root` memutus akses ke sesi user.
5. **Batas `/dev/uinput` vs Compositor/`libei`:** `/dev/uinput` menembus batas kernel (butuh grup `input`/udev rule dan rentan diblokir sandbox/Flatpak, plus rawan terkena kurva akselerasi `libinput` jika relatif), sedangkan `wlr-virtual-pointer`, **`libei`/`reis`**, dan `XTest` berada di ruang koordinat compositor.
6. **Multi-Seat (`seat0` vs `seat1`):** Perangkat fisik dipartisi berdasarkan tag `ID_SEAT` di `udev`; agen terikat ke seat sesi tempat ia berjalan.

---

## 4. Pohon Keputusan *Runtime Capability Probe* (`probe_platform()`)

Agar tidak ada konfigurasi manual dan tidak memicu ledakan matriks, `subpixel-mcp` **tidak pernah mengecek `/etc/os-release` atau `$XDG_CURRENT_DESKTOP`**. Ia meniru pola **`winit`**, **`Chromium Ozone`**, **`ashpd`**, dan **`libseat`**:

1. **Pemisahan ABI vs Protokol Wire (`#[cfg]`):**
   - `#[cfg(unix)]` (selain macOS/Redox) dipakai untuk protokol bersama **Linux + FreeBSD + OpenBSD + NetBSD** (Wayland, X11, PipeWire, D-Bus).
   - `#[cfg(target_os = "linux")]` hanya mengunci syscall/ioctl khusus kernel Linux (seperti `/dev/uinput` atau ioctl `DRM`).
2. **Probing Soket & Registry Secara Independen per 4 Axis PAL:**
   - **Axis 1 (`FrameSource`, Wajib):** Coba connect socket Wayland (`wl_registry` roundtrip) → pilih `ext-image-copy-capture-v1` / `wlr-screencopy` / `export-dmabuf` → fallback D-Bus `ScreenCast` + `PipeWire`. Jika Wayland tidak ada, probe socket X11 (`x11rb`) → `MIT-SHM` + `DAMAGE` + `RANDR` → fallback `GetImage`. Jika driver tidak menyediakan `damage_rects`, `subpixel-core` menyintesis *dirty tiles* lewat hashing 16×16.
   - **Axis 2 (`InputSink`, Wajib):** Probe independen `wlr-virtual-pointer`/`virtual-keyboard` → `RemoteDesktop` portal + `libei`/`reis` → `XTest` → `/dev/uinput` (`EV_ABS` + `xkbcommon`).
   - **Axis 3 (`WindowTreeSource`, Opsional):** Probe `ext-foreign-toplevel-list-v1` / `zwlr_foreign_toplevel_manager_v1` / IPC (`SWAYSOCK`) / X11 `EWMH`. Jika tidak ada → `SingleRootSurface(0, 0, W, H)` (**tidak pernah gagal**).
   - **Axis 4 (`SemanticTreeSource`, Opsional):** Probe `org.a11y.Bus` & `org.a11y.Status.IsEnabled` (`AT-SPI2`), atau `IUIAutomation` (Win), atau `AXUIElement` (macOS). Jika tidak ada (atau pada custom UI tanpa **`AccessKit`** / di **Redox OS**) → `None` (**USSG fallback 100% ke byte segmentation + JEPA**).
3. **Laporan Transparan (`CapabilityManifest`):**
   - Hasil probe dipublikasikan pada resource MCP `subpixel://telemetry/capabilities` dengan level: `Full`, `VisualAndWindow`, atau `MinimalByteOnly`.

---

## 5. Kata Kunci Riset yang Tepat untuk Eksplorasi Lanjutan Komunitas

| Domain | Kata Kunci Presisi yang Wajib Dipakai |
|---|---|
| **Portabilitas ABI & Seat** | `libseat`, `seatd`, `elogind`, `systemd-logind`, `PAM` (`pam_systemd`), `XDG_RUNTIME_DIR`, `DRM master`, `drm-kmod` (`LinuxKPI`), `wscons` (`wskbd`, `wsmouse`, `wsmux`), `Xenocara` |
| **Wayland & Compositor** | `ext-image-copy-capture-v1`, `zwlr_screencopy_manager_v1`, `zwlr_export_dmabuf_manager_v1`, `ext-foreign-toplevel-list-v1`, `wlroots`, `Smithay`, `Aquamarine`, `PipeWire` (`SPA_META_VideoDamage`) |
| **Input Lintas Stack** | `zwlr_virtual_pointer_manager_v1`, `zwp_virtual_keyboard_manager_v1`, `libei` / `libeis` / `liboeffis` / `reis`, `org.freedesktop.portal.RemoteDesktop`, `libxkbcommon`, `libinput`, `XTest`, `/dev/uinput` (`EV_ABS` + `INPUT_PROP_DIRECT`), `SendInput`, `CGEventPost` |
| **Semantic & Custom UI** | `AT-SPI2` (`org.a11y.Bus`, `org.a11y.atspi`), **`AccessKit`** (`accesskit_unix`, `accesskit_windows`, `accesskit_macos`), `IUIAutomation`, `AXUIElement` / `NSAccessibility` |
| **Redox OS** | `Orbital`, `orbital:` / `display:` schemes, `inputd`, `vesad`, `virtio-gpud`, `orbclient`, `redox_syscall`, `x86_64-unknown-redox`, Wayland-in-Orbital (`Smithay`) |
| **Arsitektur Capability** | *Orthogonal Axis Decomposition*, *Socket/Registry Reachability Probing*, *Graceful Degradation Ladder*, *Minimal Common Denominator Contract*, `CapabilityManifest`, *Synthetic Damage Fallback* |
