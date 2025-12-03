# DFIS - DaFont Installer Script
#
# Copyright (C) 2025 egoistpizza
#
# This program is free software: you can redistribute it and/or modify
# it under the terms of the GNU General Public License as published by
# the Free Software Foundation, either version 3 of the License, or
# (at your option) any later version.
#
# This program is distributed in the hope that it will be useful,
# but WITHOUT ANY WARRANTY; without even the implied warranty of
# MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
# GNU General Public License for more details.
#
# You should have received a copy of the GNU General Public License
# along with this program.  If not, see <http://www.gnu.org/licenses/>.
#
# SPDX-License-Identifier: GPL-3.0-only


import os
import sys
import shutil
import zipfile
import requests
import threading
import ctypes
import customtkinter as ctk
from bs4 import BeautifulSoup
import winreg

ctk.set_appearance_mode("System")
ctk.set_default_color_theme("blue")

class DFIS(ctk.CTk):
    def __init__(self):
        super().__init__()

        self.title("DFIS")
        self.geometry("600x500")
        self.resizable(False, False)

        self.label = ctk.CTkLabel(self, text="Paste DaFont Link:", font=("Segoe UI", 16, "bold"))
        self.label.pack(pady=(20, 5))

        self.url_entry = ctk.CTkEntry(self, width=450, placeholder_text="e.g. https://www.dafont.com/cool-vibes.font")
        self.url_entry.pack(pady=5)

        self.btn_download = ctk.CTkButton(self, text="Install Font", command=self.start_process_thread)
        self.btn_download.pack(pady=15)

        self.log_box = ctk.CTkTextbox(self, width=550, height=300, state="disabled")
        self.log_box.pack(pady=10)

        self.temp_dir = os.path.join(os.getcwd(), "dfis_temp")

    def log(self, message):
        self.log_box.configure(state="normal")
        self.log_box.insert("end", f"> {message}\n")
        self.log_box.see("end")
        self.log_box.configure(state="disabled")

    def start_process_thread(self):
        url = self.url_entry.get()
        if not url:
            self.log("Hey, I need a link first!")
            return
        
        self.btn_download.configure(state="disabled")
        threading.Thread(target=self.process_font, args=(url,), daemon=True).start()

    def process_font(self, url):
        try:
            self.log("Starting up...")
            
            download_url = self.get_download_link(url)
            if not download_url:
                raise Exception("Couldn't find a download button.")

            self.log(f"Got the link! Downloading...")
            zip_path = self.download_file(download_url)
            
            extract_path = self.extract_zip(zip_path)
            
            font_files = self.find_all_fonts(extract_path)
            
            if not font_files:
                raise Exception("Weird, the zip file is empty.")
            
            self.log(f"Found {len(font_files)} font files.")

            installed_count = 0
            for font in font_files:
                if self.install_font(font):
                    installed_count += 1
            
            if installed_count > 0:
                self.refresh_system_fonts()
                self.log(f"Done! Installed {installed_count} fonts.")
                self.log("You might need to restart your apps.")
            else:
                self.log("Something went wrong. No fonts installed.")

        except Exception as e:
            self.log(f"ERROR: {str(e)}")
        finally:
            self.cleanup()
            self.btn_download.configure(state="normal")

    def get_download_link(self, page_url):
        headers = {'User-Agent': 'Mozilla/5.0'}
        response = requests.get(page_url, headers=headers)
        response.raise_for_status()
        
        soup = BeautifulSoup(response.text, 'html.parser')
        for a in soup.find_all('a', href=True):
            if '/dl/?f=' in a['href']:
                if a['href'].startswith('//'):
                    return "https:" + a['href']
                elif a['href'].startswith('/'):
                    return "https://www.dafont.com" + a['href']
                return a['href']
        return None

    def download_file(self, url):
        if not os.path.exists(self.temp_dir):
            os.makedirs(self.temp_dir)
        
        local_filename = os.path.join(self.temp_dir, "font_pack.zip")
        with requests.get(url, stream=True) as r:
            r.raise_for_status()
            with open(local_filename, 'wb') as f:
                for chunk in r.iter_content(chunk_size=8192):
                    f.write(chunk)
        return local_filename

    def extract_zip(self, zip_path):
        extract_to = os.path.join(self.temp_dir, "extracted")
        with zipfile.ZipFile(zip_path, 'r') as zip_ref:
            zip_ref.extractall(extract_to)
        return extract_to

    def find_all_fonts(self, folder):
        font_list = []
        for root, dirs, files in os.walk(folder):
            for file in files:
                if file.lower().endswith((".otf", ".ttf")):
                    font_list.append(os.path.join(root, file))
        return font_list

    def install_font(self, font_path):
        try:
            user_fonts_dir = os.path.join(os.environ['LOCALAPPDATA'], 'Microsoft', 'Windows', 'Fonts')
            if not os.path.exists(user_fonts_dir):
                os.makedirs(user_fonts_dir)

            file_name = os.path.basename(font_path)
            dest_path = os.path.join(user_fonts_dir, file_name)

            shutil.copy2(font_path, dest_path)
            
            key = winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows NT\CurrentVersion\Fonts", 0, winreg.KEY_SET_VALUE)
            
            font_name_reg = os.path.splitext(file_name)[0] + " (TrueType)"
            
            winreg.SetValueEx(key, font_name_reg, 0, winreg.REG_SZ, dest_path)
            winreg.CloseKey(key)
            
            self.log(f"Installed: {file_name}")
            return True

        except Exception as e:
            self.log(f"Error ({os.path.basename(font_path)}): {e}")
            return False

    def refresh_system_fonts(self):
        try:
            HWND_BROADCAST = 0xFFFF
            WM_FONTCHANGE = 0x001D
            ctypes.windll.user32.SendMessageW(HWND_BROADCAST, WM_FONTCHANGE, 0, 0)
        except Exception as e:
            self.log(f"Refresh warning: {e}")

    def cleanup(self):
        if os.path.exists(self.temp_dir):
            try:
                shutil.rmtree(self.temp_dir)
            except Exception:
                pass

if __name__ == "__main__":
    app = DFIS()
    app.mainloop()
