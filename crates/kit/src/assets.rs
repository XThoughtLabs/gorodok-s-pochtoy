//! Доступ к файлам игры. На Windows это папка `assets` рядом с программой, на
//! Android это содержимое APK.

use macroquad::texture::{FilterMode, Image, Texture2D};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Список файлов игры по кодам: `assets/manifest.json`. Его пишет инструмент подготовки.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Manifest {
    /// Код картинки и путь к файлу от папки `assets`.
    #[serde(default)]
    pub images: BTreeMap<String, String>,
    /// Код героя и путь к его `kukla.json` от папки `assets`.
    #[serde(default)]
    pub puppets: BTreeMap<String, String>,
}

/// Полный путь к файлу игры для движка.
pub fn asset_path(rel: &str) -> String {
    #[cfg(target_os = "android")]
    {
        rel.to_string()
    }
    #[cfg(not(target_os = "android"))]
    {
        // Сначала папка рядом с программой, потом текущая папка: так работает и готовая
        // сборка, и запуск из папки репозитория.
        let beside = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("assets")));
        let root = match beside {
            Some(d) if d.is_dir() => d,
            _ => std::path::PathBuf::from("assets"),
        };
        root.join(rel).to_string_lossy().into_owned()
    }
}

/// Читает файл игры целиком.
pub async fn load_bytes(rel: &str) -> Result<Vec<u8>, String> {
    macroquad::file::load_file(&asset_path(rel))
        .await
        .map_err(|e| format!("{rel}: {e:?}"))
}

/// Читает и разбирает список файлов игры.
pub async fn load_manifest() -> Result<Manifest, String> {
    let bytes = load_bytes("manifest.json").await?;
    serde_json::from_slice(&bytes).map_err(|e| format!("manifest.json: {e}"))
}

/// Читает картинку и делает из неё текстуру со сглаживанием.
pub async fn load_texture(rel: &str) -> Result<Texture2D, String> {
    let bytes = load_bytes(rel).await?;
    let image = Image::from_file_with_format(&bytes, None).map_err(|e| format!("{rel}: {e:?}"))?;
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Linear);
    Ok(texture)
}

/// Папка файла: путь без последней части.
pub fn parent_dir(rel: &str) -> &str {
    rel.rfind('/').map_or("", |i| &rel[..i])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parent_dir_cuts_last_part() {
        assert_eq!(parent_dir("geroi/golub/kukla.json"), "geroi/golub");
        assert_eq!(parent_dir("manifest.json"), "");
    }

    #[test]
    fn manifest_reads_with_missing_sections() {
        let m: Manifest =
            serde_json::from_str("{\"images\":{\"fon\":\"fony/ploshchad.png\"}}").unwrap();
        assert_eq!(m.images["fon"], "fony/ploshchad.png");
        assert!(m.puppets.is_empty());
    }
}
