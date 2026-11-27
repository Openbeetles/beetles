# Beetle Configure UI

[中文](README.zh-CN.md)

## What is this?

**Beetle Configure UI** is the browser-based setup page for Beetle devices.
Open it from the device address or the online page, connect to your Beetle, then configure WiFi, LLM, channels, and other options.

## What you can do here

After you connect to a Beetle device, this page lets you:

- Set or change the **pairing code** (required for saving config).
- Configure **WiFi** (scan and connect).
- Configure **channels**: Telegram, Feishu, DingTalk, WeCom, QQ, Webhook (tokens, keys, toggles).
- Configure **LLM**: API key, model, provider, compatible API URL (e.g. Ollama).
- Set **proxy**, **search keys**, and related options.
- View **system info**, **restart**, and **factory reset**.

All write operations require the correct pairing code; the UI sends it for you.

## Who should read this page

- **End users**: read the next section for the fastest way to open the config page and set up a device.
- **Developers**: skip to [For developers: local work and release](#for-developers-local-work-and-release).

---

## For end users: how to use

### Prerequisites (required before using the config page)

You must have both of the following:

1. **A device with Beetle firmware flashed.**  
   The config page only talks to a device running **Beetle OS** firmware. If you have not flashed the firmware yet, build and flash it first (see the **parent repo’s README or docs** for build and flash instructions). This UI does not replace the need for a flashed device.

2. **The device powered on and reachable.**
   - **First use / not yet on your WiFi:** The device will open a **WiFi hotspot** with SSID **Beetle** (no password). Your phone or PC must **connect to this hotspot**; then open **http://192.168.4.1**. If this is a Linux embedded device and its STA side is already in `192.168.4.0/24`, Beetle moves the hotspot to **http://172.16.42.1** to avoid the subnet conflict.
   - **After WiFi is configured:** The device joins your router. Your phone or PC must be on the **same LAN** as the device; use the router-assigned device IP.

**Important:** Whether you open the config page from the device URL or an online URL, your browser must be on the same network as the device (Beetle hotspot or same LAN). Otherwise the page cannot talk to the device.

---

### Option A – Use the device address with the config page

Use the device’s own address as the **Device URL** inside this Configure UI.

**When the device is not yet on your WiFi (first use):**

1. Power on the device → it opens hotspot **Beetle** (no password).
2. On your phone or PC, **connect to the WiFi “Beetle”**.
3. Open this Configure UI and enter **http://192.168.4.1** as the **Device URL**. If this is a Linux embedded device and its STA side already uses `192.168.4.0/24`, enter **http://172.16.42.1** instead.

Only the device is on that hotspot.

**When the device is already on your WiFi:**

- From any browser on the **same LAN**, enter the router-assigned device IP as the **Device URL**.

**First time on the config page:** Set a **6-digit pairing code**. It protects all write operations; secrets stay on the device. If you forget it, use **Factory reset** from the config page (you must still be able to open the page).

---

### Option B – Open the config page from the online URL

You open the same setup page from the internet (for example **https://openbeetles.github.io/beetles/**). To actually configure a device, your browser still needs to reach that device on the same network.

**Step-by-step when using the online address:**

1. **Prepare the device**  
   - Flash Beetle firmware to your hardware (see parent repo docs if needed).  
   - Power on the device.

2. **Put your phone or PC on the same network as the device**  
   - **Not yet on WiFi:** Connect your phone/PC to the device’s hotspot **Beetle** (no password).  
   - **Already on WiFi:** Ensure your phone/PC and the device are on the same LAN (e.g. same home/office router).

3. **Open the online config page**  
   - In the browser go to: **https://openbeetles.github.io/beetles/**

4. **Enter the device address in the page**
   - In the config UI, find the **”Device URL”** (设备地址) field.
   - When connected to the device’s hotspot, normally enter **http://192.168.4.1**. If this is a Linux embedded device and its STA side already uses `192.168.4.0/24`, enter **http://172.16.42.1** instead. When on the same LAN, enter the router-assigned IP.
   - Save. The page will then talk to the device at that address.

5. **Set pairing code and configure**  
   - On first use, set a **6-digit pairing code** on the config page.  
   - After that, you can configure WiFi, channels, LLM, etc. All write operations use this code (the UI sends it for you).

**If the page says it cannot reach the device:** Check that (1) the device is powered on, (2) you are connected to the **Beetle** hotspot or the **same LAN** as the device, and (3) the device address you entered is correct—try **http://192.168.4.1** first when on the hotspot; if this is a Linux embedded device and its STA side already uses `192.168.4.0/24`, try **http://172.16.42.1**; when on the same LAN, use the device’s LAN IP.

**Using the online URL only to preview:** You can open the online page without a device to view the interface. To read or change config, you still need a device on the same network.

---

### First-time setup and pairing code

Firmware update note:

Current Beetle mainline no longer provides official OTA upgrade support. Mainline firmware replacement uses browser USB flashing, serial flashing, and factory reflash. If you need OTA, slim the feature set, redesign the partition table, or contact us for a custom build.

- **First access:** Set a **6-digit pairing code** on the config page. It protects save/restart/factory reset; secrets are stored on the device only.
- **Forgot the code:** Use **Factory reset** from the config page (you must still be able to open the page and run the action).

More detail: see the parent repo’s docs, especially `docs/en-us/configuration.md` and `docs/en-us/config-api.md`.

---

## For developers: local work and release

### Prerequisites

- Node.js 20+  
- npm
- Rust toolchain (`rustup`, `cargo`)
- Tauri desktop prerequisites for your OS: <https://v2.tauri.app/start/prerequisites/>

### Commands

| Command          | Description                |
|------------------|----------------------------|
| `npm ci`         | Install dependencies       |
| `npm run dev`    | Start dev server           |
| `npm run build`  | TypeScript + Vite build    |
| `npm run lint`   | Run ESLint                 |
| `npm run preview`| Preview production build   |
| `npm run tauri dev` | Run the same UI in a Tauri desktop shell |
| `npm run tauri build` | Build the desktop shell package |

### Local development

```bash
cd configure-ui
npm ci
npm run dev
```

During local development, open the page in a browser that can reach the target Beetle device.

### Desktop shell

`configure-ui` now also ships with a minimal Tauri desktop shell under `src-tauri/`.
The shell does **not** add or remove product features. It only wraps the existing React/Vite UI as a desktop app, so all current device URL, pairing code, config, and API flows stay unchanged.

```bash
cd configure-ui
npm ci
npm run tauri dev
```

For production packaging:

```bash
cd configure-ui
npm ci
npm run tauri build
```

### Design and style

- UI and style rules (tokens, layout, no hardcoded colors): **docs/DESIGN.md**.
- Follow the design constraints when adding or changing UI.
- Desktop shell baseline, versioning, and CI/release notes: **docs/DESKTOP_SHELL.md**.

### Deployment

A built version can be published to GitHub Pages.
If you maintain the web release, use the repository Pages settings and workflow for that deployment.

### Built-in skills

The Skills page lists static skills bundled with the device software. You can read
skill content and enable or disable each skill. Content is read-only: creating,
editing, deleting, and importing skills from a URL are not supported. Runtime
skills and capability atoms remain part of the device runtime governance rather
than this static-skill list.
