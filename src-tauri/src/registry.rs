#[cfg(windows)]
mod windows_impl {
    use std::env;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
    use winreg::RegKey;

    const MENU_KEY_NAME: &str = "WinCipherConvert";
    const MENU_DISPLAY_NAME: &str = "Convert";
    const MARKER_EXE_VALUE: &str = "WinCipherExe";
    const MARKER_SCHEMA_VALUE: &str = "WinCipherSchema";
    const SCHEMA_VERSION: &str = "1";

    const IMAGE_PNG_TARGETS: &[(&str, &str)] = &[
        ("jpg", "JPG"),
        ("webp", "WEBP"),
        ("bmp", "BMP"),
        ("gif", "GIF"),
        ("tiff", "TIFF"),
    ];
    const IMAGE_JPG_TARGETS: &[(&str, &str)] = &[
        ("png", "PNG"),
        ("webp", "WEBP"),
        ("bmp", "BMP"),
        ("gif", "GIF"),
        ("tiff", "TIFF"),
    ];
    const IMAGE_WEBP_TARGETS: &[(&str, &str)] = &[
        ("png", "PNG"),
        ("jpg", "JPG"),
        ("gif", "GIF"),
        ("bmp", "BMP"),
    ];

    const AUDIO_MP3_TARGETS: &[(&str, &str)] = &[
        ("wav", "WAV"),
        ("flac", "FLAC"),
        ("aac", "AAC"),
        ("m4a", "M4A"),
        ("aiff", "AIFF"),
    ];
    const AUDIO_WAV_TARGETS: &[(&str, &str)] = &[
        ("flac", "FLAC"),
        ("mp3", "MP3"),
        ("aac", "AAC"),
        ("m4a", "M4A"),
        ("aiff", "AIFF"),
    ];
    const AUDIO_FLAC_TARGETS: &[(&str, &str)] = &[
        ("wav", "WAV"),
        ("mp3", "MP3"),
        ("aac", "AAC"),
        ("m4a", "M4A"),
        ("aiff", "AIFF"),
    ];
    const AUDIO_AAC_TARGETS: &[(&str, &str)] = &[
        ("wav", "WAV"),
        ("flac", "FLAC"),
        ("mp3", "MP3"),
        ("m4a", "M4A"),
        ("aiff", "AIFF"),
    ];
    const AUDIO_M4A_TARGETS: &[(&str, &str)] = &[
        ("wav", "WAV"),
        ("flac", "FLAC"),
        ("mp3", "MP3"),
        ("aac", "AAC"),
        ("aiff", "AIFF"),
    ];
    const AUDIO_OGG_TARGETS: &[(&str, &str)] = &[
        ("wav", "WAV"),
        ("flac", "FLAC"),
        ("mp3", "MP3"),
        ("aac", "AAC"),
        ("m4a", "M4A"),
        ("aiff", "AIFF"),
    ];
    const AUDIO_AIFF_TARGETS: &[(&str, &str)] = &[
        ("wav", "WAV"),
        ("flac", "FLAC"),
        ("mp3", "MP3"),
        ("aac", "AAC"),
        ("m4a", "M4A"),
    ];
    const AUDIO_CAF_TARGETS: &[(&str, &str)] = &[
        ("wav", "WAV"),
        ("flac", "FLAC"),
        ("mp3", "MP3"),
        ("aac", "AAC"),
        ("m4a", "M4A"),
        ("aiff", "AIFF"),
    ];

    const DOC_TARGETS: &[(&str, &str)] = &[
        ("docx", "DOCX"),
        ("md", "MARKDOWN"),
        ("html", "HTML"),
    ];
    const DOCX_TARGETS: &[(&str, &str)] = &[
        ("md", "MARKDOWN"),
        ("html", "HTML"),
        ("pdf", "PDF"),
    ];
    const PDF_TARGETS: &[(&str, &str)] = &[
        ("png", "PNG"),
        ("jpg", "JPG"),
    ];

    /// Source file extensions and their supported conversion targets from `src/config/data.ts`.
    const CONVERSION_MAP: &[(&str, &[(&str, &str)])] = &[
        (".png", IMAGE_PNG_TARGETS),
        (".jpg", IMAGE_JPG_TARGETS),
        (".jpeg", IMAGE_JPG_TARGETS),
        (".jfif", IMAGE_JPG_TARGETS),
        (".webp", IMAGE_WEBP_TARGETS),
        (".mp3", AUDIO_MP3_TARGETS),
        (".wav", AUDIO_WAV_TARGETS),
        (".wave", AUDIO_WAV_TARGETS),
        (".flac", AUDIO_FLAC_TARGETS),
        (".aac", AUDIO_AAC_TARGETS),
        (".m4a", AUDIO_M4A_TARGETS),
        (".ogg", AUDIO_OGG_TARGETS),
        (".oga", AUDIO_OGG_TARGETS),
        (".aiff", AUDIO_AIFF_TARGETS),
        (".aif", AUDIO_AIFF_TARGETS),
        (".aifc", AUDIO_AIFF_TARGETS),
        (".caf", AUDIO_CAF_TARGETS),
        (".doc", DOC_TARGETS),
        (".docx", DOCX_TARGETS),
        (".pdf", PDF_TARGETS),
    ];

    fn current_exe_string() -> Result<String, String> {
        env::current_exe()
            .map(|path| path.to_string_lossy().into_owned())
            .map_err(|error| format!("Failed to resolve executable path: {error}"))
    }

    fn base_menu_path(src_ext: &str) -> String {
        format!(r"Software\Classes\SystemFileAssociations\{src_ext}\shell\{MENU_KEY_NAME}")
    }

    fn is_up_to_date(hkcu: &RegKey, exe_path: &str) -> bool {
        let Some((first_ext, _)) = CONVERSION_MAP.first() else {
            return true;
        };

        let Ok(key) = hkcu.open_subkey_with_flags(base_menu_path(first_ext), KEY_READ) else {
            return false;
        };

        let Ok(registered_exe) = key.get_value::<String, _>(MARKER_EXE_VALUE) else {
            return false;
        };
        let Ok(registered_schema) = key.get_value::<String, _>(MARKER_SCHEMA_VALUE) else {
            return false;
        };

        registered_exe == exe_path && registered_schema == SCHEMA_VERSION
    }

    pub fn register_context_menus_if_needed() -> Result<(), String> {
        let exe_path = current_exe_string()?;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);

        if is_up_to_date(&hkcu, &exe_path) {
            return Ok(());
        }

        register_with_exe(&hkcu, &exe_path)
    }

    pub fn register_context_menus() -> Result<(), String> {
        let exe_path = current_exe_string()?;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        register_with_exe(&hkcu, &exe_path)
    }

    fn register_with_exe(hkcu: &RegKey, exe_path: &str) -> Result<(), String> {
        let icon_value = format!("\"{exe_path}\"");

        for (src_ext, targets) in CONVERSION_MAP {
            let base_path = base_menu_path(src_ext);
            let _ = hkcu.delete_subkey_all(&base_path);

            let (menu_key, _) = hkcu
                .create_subkey(&base_path)
                .map_err(|error| format!("Failed to create menu key for {src_ext}: {error}"))?;

            menu_key
                .set_value("MUIVerb", &MENU_DISPLAY_NAME)
                .map_err(|error| error.to_string())?;
            menu_key
                .set_value("Icon", &icon_value)
                .map_err(|error| error.to_string())?;
            menu_key
                .set_value("SubCommands", &"")
                .map_err(|error| error.to_string())?;

            if *src_ext == ".png" {
                menu_key
                    .set_value(MARKER_EXE_VALUE, &exe_path)
                    .map_err(|error| error.to_string())?;
                menu_key
                    .set_value(MARKER_SCHEMA_VALUE, &SCHEMA_VERSION)
                    .map_err(|error| error.to_string())?;
            }

            for (target_ext, label) in *targets {
                let sub_path = format!(r"{base_path}\shell\to_{target_ext}");
                let (sub_key, _) = hkcu
                    .create_subkey(&sub_path)
                    .map_err(|error| error.to_string())?;

                sub_key
                    .set_value("MUIVerb", label)
                    .map_err(|error| error.to_string())?;

                let (cmd_key, _) = sub_key
                    .create_subkey("command")
                    .map_err(|error| error.to_string())?;
                let cmd = format!("\"{exe_path}\" --convert {target_ext} \"%1\"");
                cmd_key
                    .set_value("", &cmd)
                    .map_err(|error| error.to_string())?;
            }
        }

        Ok(())
    }

    pub fn unregister_context_menus() -> Result<(), String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);

        for (src_ext, _) in CONVERSION_MAP {
            let _ = hkcu.delete_subkey_all(base_menu_path(src_ext));
        }

        Ok(())
    }
}

#[cfg(windows)]
pub use windows_impl::{
    register_context_menus, register_context_menus_if_needed, unregister_context_menus,
};

#[cfg(not(windows))]
pub fn register_context_menus_if_needed() -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
pub fn register_context_menus() -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
pub fn unregister_context_menus() -> Result<(), String> {
    Ok(())
}
