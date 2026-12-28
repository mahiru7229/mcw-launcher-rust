use crate::{MinecraftError, Result};
use mcw_models::minecraft::{AssetIndex, VersionMetadata};
use mcw_models::progress::{ProgressEvent, ProgressSink, ProgressStage};
use mcw_models::MOJANG_RESOURCES_URL;
use mcw_net::{DownloadClient, DownloadRequest};
use mcw_storage::LauncherPaths;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const DEFAULT_CONCURRENCY: usize = 32;

#[derive(Debug, Clone)]
pub struct PreparedAssets {
    pub index_id: String,
    pub game_assets_dir: PathBuf,
}

pub struct AssetManager<'a> {
    paths: &'a LauncherPaths,
    client: &'a DownloadClient,
}

impl<'a> AssetManager<'a> {
    pub fn new(paths: &'a LauncherPaths, client: &'a DownloadClient) -> Self {
        Self { paths, client }
    }

    pub async fn ensure_assets(
        &self,
        version: &VersionMetadata,
        progress: Arc<dyn ProgressSink>,
    ) -> Result<String> {
        Ok(self
            .ensure_assets_for_instance(version, None, progress)
            .await?
            .index_id)
    }

    pub async fn ensure_assets_for_instance(
        &self,
        version: &VersionMetadata,
        game_dir: Option<&Path>,
        progress: Arc<dyn ProgressSink>,
    ) -> Result<PreparedAssets> {
        let Some(index_info) = version.asset_index.as_ref() else {
            let fallback_id = version
                .assets
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "legacy".to_string());
            progress.on_progress(ProgressEvent {
                stage: ProgressStage::DownloadingAssets,
                message: "No asset index declared (using bundled/legacy resources)".to_string(),
                current: 1,
                total: 1,
            });
            return Ok(PreparedAssets {
                index_id: fallback_id,
                game_assets_dir: self.paths.assets_dir().join("virtual").join("legacy"),
            });
        };

        let index_path = self.paths.asset_index_path(&index_info.id);
        let index_req = DownloadRequest::new(&index_info.url, &index_path)
            .with_sha1(Some(index_info.sha1.clone()))
            .with_size(index_info.size);
        self.client.download_file(&index_req).await?;

        let paths_owned = self.paths.clone();
        let index_path_owned = index_path.clone();
        let (index, cached_count, requests) = tokio::task::spawn_blocking(
            move || -> Result<(AssetIndex, u64, Vec<DownloadRequest>)> {
                let raw = fs::read_to_string(&index_path_owned)?;
                let index: AssetIndex = serde_json::from_str(&raw)?;
                let (cached, reqs) = collect_missing_asset_requests(&paths_owned, &index)?;
                Ok((index, cached, reqs))
            },
        )
        .await
        .map_err(|e| MinecraftError::InvalidMetadata(format!("Asset scan task error: {e}")))??;
        let missing_total = requests.len() as u64;
        let total_unique = cached_count + missing_total;

        if missing_total == 0 {
            progress.on_progress(ProgressEvent {
                stage: ProgressStage::DownloadingAssets,
                message: format!("All {total_unique} assets verified (cached)"),
                current: total_unique,
                total: total_unique,
            });
        } else {
            progress.on_progress(ProgressEvent {
                stage: ProgressStage::DownloadingAssets,
                message: format!(
                    "Assets: {cached_count} cached, downloading {missing_total} missing..."
                ),
                current: 0,
                total: missing_total,
            });

            let prog_dl = Arc::clone(&progress);
            self.client
                .download_batch(requests, DEFAULT_CONCURRENCY, move |done, tot| {
                    prog_dl.on_progress(ProgressEvent {
                        stage: ProgressStage::DownloadingAssets,
                        message: format!("Missing assets {done}/{tot} ({cached_count} cached)"),
                        current: done,
                        total: tot,
                    });
                })
                .await?;
        }

        let index_id = index_info.id.clone();
        let paths_mat = self.paths.clone();
        let game_dir_owned = game_dir.map(Path::to_path_buf);
        let index_id_mat = index_id.clone();
        let game_assets_dir = tokio::task::spawn_blocking(move || {
            materialize_legacy_assets(&paths_mat, &index_id_mat, &index, game_dir_owned.as_deref())
        })
        .await
        .map_err(|e| {
            MinecraftError::InvalidMetadata(format!("Asset materialization task error: {e}"))
        })??;

        Ok(PreparedAssets {
            index_id,
            game_assets_dir,
        })
    }
}

/// Materializes virtual legacy (`assets/virtual/<index_id>/`) and/or pre-1.6 (`<game_dir>/resources/`)
/// assets from hashed object storage, copying only missing or size-mismatched files.
pub fn materialize_legacy_assets(
    paths: &LauncherPaths,
    index_id: &str,
    index: &AssetIndex,
    game_dir: Option<&Path>,
) -> Result<PathBuf> {
    let default_virtual_dir = paths.assets_dir().join("virtual").join("legacy");
    if !index.is_virtual && !index.map_to_resources {
        return Ok(default_virtual_dir);
    }

    let safe_index_id = index_id.trim();
    let virtual_dir =
        if !safe_index_id.is_empty() && safe_index_id != "legacy" && safe_index_id != "pre-1.6" {
            LauncherPaths::safe_join_relative(&paths.assets_dir().join("virtual"), safe_index_id)?
        } else if safe_index_id == "pre-1.6" {
            paths.assets_dir().join("virtual").join("pre-1.6")
        } else {
            default_virtual_dir.clone()
        };

    let resources_dir = game_dir.map(|gd| gd.join("resources"));

    let mut targets: Vec<PathBuf> = Vec::new();
    if index.is_virtual {
        targets.push(virtual_dir.clone());
    }
    if index.map_to_resources {
        if let Some(ref res_dir) = resources_dir {
            targets.push(res_dir.clone());
        } else if !index.is_virtual {
            targets.push(virtual_dir.clone());
        }
    }

    for (rel_name, obj) in &index.objects {
        let hash = obj.hash.trim().to_ascii_lowercase();
        if hash.len() < 2 {
            continue;
        }
        let src = paths.asset_object_path(&hash)?;
        if !src.is_file() {
            continue;
        }
        for root in &targets {
            let dest = LauncherPaths::safe_join_relative(root, rel_name)?;
            if let Ok(meta) = fs::metadata(&dest) {
                if meta.is_file() && meta.len() == obj.size {
                    continue;
                }
            }
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&src, &dest)?;
        }
    }

    if index.map_to_resources {
        if let Some(res_dir) = resources_dir {
            return Ok(res_dir);
        }
    }
    Ok(virtual_dir)
}

/// Scans unique asset objects against `<cache_root>/assets/objects` and returns
/// `(cached_count, missing_download_requests)` without touching SSD for valid cached files.
fn collect_missing_asset_requests(
    paths: &LauncherPaths,
    index: &AssetIndex,
) -> Result<(u64, Vec<DownloadRequest>)> {
    let mut seen = std::collections::HashSet::with_capacity(index.objects.len());
    let mut requests = Vec::new();
    let mut cached_count = 0u64;

    for obj in index.objects.values() {
        let hash = obj.hash.trim().to_ascii_lowercase();
        if hash.len() < 2 || !seen.insert(hash.clone()) {
            continue;
        }
        let dest = paths.asset_object_path(&hash)?;
        if let Ok(meta) = fs::metadata(&dest) {
            if meta.is_file() && meta.len() == obj.size {
                cached_count += 1;
                continue;
            }
        }
        let url = format!("{MOJANG_RESOURCES_URL}/{}/{hash}", &hash[..2]);
        requests.push(
            DownloadRequest::new(url, dest)
                .with_sha1(Some(hash))
                .with_size(obj.size),
        );
    }

    Ok((cached_count, requests))
}

#[cfg(test)]
mod tests {
    use super::{collect_missing_asset_requests, materialize_legacy_assets};
    use mcw_models::minecraft::{AssetIndex, AssetObject};
    use mcw_storage::LauncherPaths;
    use std::collections::HashMap;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn reuses_cached_assets_including_zero_byte_and_queues_only_missing() {
        let dir = tempdir().unwrap();
        let paths = LauncherPaths::portable(dir.path());
        paths.initialize().unwrap();

        let h_ok = "aa11223344556677889900112233445566778899";
        let h_zero = "bb11223344556677889900112233445566778899";
        let h_bad_size = "cc11223344556677889900112233445566778899";
        let h_missing = "dd11223344556677889900112233445566778899";

        for (hash, bytes) in [
            (h_ok, b"hello".as_slice()),
            (h_zero, b"".as_slice()),
            (h_bad_size, b"short".as_slice()),
        ] {
            let p = paths.asset_object_path(hash).unwrap();
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, bytes).unwrap();
        }

        let mut objects = HashMap::new();
        objects.insert(
            "a.ogg".into(),
            AssetObject {
                hash: h_ok.into(),
                size: 5,
            },
        );
        // Duplicate hash entry should be deduplicated cleanly
        objects.insert(
            "a_dup.ogg".into(),
            AssetObject {
                hash: h_ok.into(),
                size: 5,
            },
        );
        objects.insert(
            "empty.dat".into(),
            AssetObject {
                hash: h_zero.into(),
                size: 0,
            },
        );
        objects.insert(
            "stale.json".into(),
            AssetObject {
                hash: h_bad_size.into(),
                size: 99,
            },
        );
        objects.insert(
            "missing.png".into(),
            AssetObject {
                hash: h_missing.into(),
                size: 42,
            },
        );

        let index = AssetIndex {
            is_virtual: false,
            map_to_resources: false,
            objects,
        };
        let (cached, missing) = collect_missing_asset_requests(&paths, &index).unwrap();
        assert_eq!(cached, 2);
        assert_eq!(missing.len(), 2);
    }

    #[test]
    fn materializes_virtual_legacy_and_pre_1_6_resources_idempotently() {
        let dir = tempdir().unwrap();
        let paths = LauncherPaths::portable(dir.path());
        paths.initialize().unwrap();
        let game_dir = dir.path().join("game");
        fs::create_dir_all(&game_dir).unwrap();

        let h_sound = "1122334455667788990011223344556677889900";
        let obj = paths.asset_object_path(h_sound).unwrap();
        fs::create_dir_all(obj.parent().unwrap()).unwrap();
        fs::write(&obj, b"ogg-bytes").unwrap();

        let mut objects = HashMap::new();
        objects.insert(
            "sound/step/grass1.ogg".into(),
            AssetObject {
                hash: h_sound.into(),
                size: 9,
            },
        );

        let virtual_index = AssetIndex {
            is_virtual: true,
            map_to_resources: false,
            objects: objects.clone(),
        };
        let v_dir =
            materialize_legacy_assets(&paths, "legacy", &virtual_index, Some(&game_dir)).unwrap();
        assert_eq!(v_dir, paths.assets_dir().join("virtual").join("legacy"));
        assert_eq!(
            fs::read(v_dir.join("sound/step/grass1.ogg")).unwrap(),
            b"ogg-bytes"
        );

        let pre16_index = AssetIndex {
            is_virtual: false,
            map_to_resources: true,
            objects,
        };
        let r_dir =
            materialize_legacy_assets(&paths, "pre-1.6", &pre16_index, Some(&game_dir)).unwrap();
        assert_eq!(r_dir, game_dir.join("resources"));
        let res_file = r_dir.join("sound/step/grass1.ogg");
        assert_eq!(fs::read(&res_file).unwrap(), b"ogg-bytes");

        // Second call is idempotent when size matches.
        let r_dir2 =
            materialize_legacy_assets(&paths, "pre-1.6", &pre16_index, Some(&game_dir)).unwrap();
        assert_eq!(r_dir2, r_dir);
    }

    #[test]
    fn rejects_traversal_paths_when_materializing_legacy_assets() {
        let dir = tempdir().unwrap();
        let paths = LauncherPaths::portable(dir.path());
        paths.initialize().unwrap();
        let game_dir = dir.path().join("game");
        fs::create_dir_all(&game_dir).unwrap();

        let h = "aa22334455667788990011223344556677889900";
        let obj = paths.asset_object_path(h).unwrap();
        fs::create_dir_all(obj.parent().unwrap()).unwrap();
        fs::write(&obj, b"bad").unwrap();

        let mut objects = HashMap::new();
        objects.insert(
            "../escape.ogg".into(),
            AssetObject {
                hash: h.into(),
                size: 3,
            },
        );
        let index = AssetIndex {
            is_virtual: false,
            map_to_resources: true,
            objects,
        };
        assert!(materialize_legacy_assets(&paths, "pre-1.6", &index, Some(&game_dir)).is_err());
    }
}
