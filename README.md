# DFIS (DaFont Installer Script)

![Version](https://img.shields.io/badge/version-1.0.0-3B8ED0?style=flat-square)
![Python](https://img.shields.io/badge/made%20with-Python-FFD43B?style=flat-square&logo=python&logoColor=306998)
![Platform](https://img.shields.io/badge/platform-Windows%2011-0078D6?style=flat-square&logo=windows&logoColor=white)
![License](https://img.shields.io/badge/license-GPLv3-555555?style=flat-square)

**DFIS** is a minimal tool that grabs fonts from DaFont and installs the entire font family automatically. No manual unzipping, no drag-and-drop.

---

## ⚡ Why use this?

Downloading fonts usually involves: *Download Zip -> Open Zip -> Find TTF/OTF files -> Double click -> Install -> Repeat for Bold/Italic...*

**DFIS** does all of that in one click. Just paste the link, and it handles the rest.

## ✨ Features

- **One-Click Magic:** Paste the DaFont link, click install. Done.
- **Smart Detection:** It scans the downloaded archive and installs **every variant** (Bold, Italic, Light, etc.) found inside.
- **No Admin Rights:** Installs fonts safely to your local user scope. No annoying admin prompts.
- **Modern UI:** Clean, dark-themed interface designed for Windows 11.

## 📥 Installation

1. Go to the [**Releases**](https://github.com/egoistpizza/DFIS/releases) page.
2. Download the `DFIS_v1.0.0.zip` file.
3. **Extract** the zip file to a folder.
4. Run `DFIS.exe` found inside.

> **Note:** If Windows SmartScreen prevents the app from starting (because I'm an indie dev without a digital certificate), click **More Info > Run Anyway**.

## 🛠️ Building from Source

If you want to build the exe yourself:

```bash
# Clone the repo
git clone https://github.com/egoistpizza/DFIS.git
cd DFIS

# Install requirements
pip install customtkinter requests beautifulsoup4 pyinstaller

# Build
pyinstaller --noconsole --onefile --name "DFIS" --clean dfis.py
```

## 📜 License

This project is licensed under the GNU GPL v3. Feel free to fork and improve it!
