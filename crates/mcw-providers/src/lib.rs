pub mod atlauncher;
pub mod cache;
pub mod curseforge;
pub mod ftb;
pub mod mod_updates;
pub mod modpack;
pub mod modpack_update;
pub mod modrinth;
pub mod pack_registry;
pub mod technic;
pub mod tournament;

pub use atlauncher::{AtLauncherClient, AtLauncherPack};
pub use cache::ApiCache;
pub use curseforge::{
    load_curseforge_api_key, load_custom_curseforge_api_key, save_curseforge_api_key_to_dotenv,
    save_custom_curseforge_api_key, strip_html_to_preview, CurseForgeAuthor, CurseForgeClient,
    CurseForgeFile, CurseForgeMod, CurseForgePagination, CurseForgeScreenshot,
    CurseForgeSearchParams, CurseForgeSearchResult,
};
pub use ftb::{FtbClient, FtbPackSummary, FtbVersionSummary};
pub use mod_updates::{
    ContentPackUpdateCandidate, LanHostingManager, ModProvenanceFile, ModProvenanceRegistry,
    ModUpdateCandidate, ModUpdateManager, TrackedModEntry,
};
pub use modpack::{
    inspect_archive_name, normalize_modloader, parse_cf_loader_id, suggest_short_instance_name,
    ExportTreeEntry, ManualDownloadItem, ModpackExportMode, ModpackExportOptions,
    ModpackInstallOptions, ModpackInstallReport, ModpackInstaller, ModpackOptionalFile,
    ModpackProgressCallback,
};
pub use modpack_update::{
    ModpackUpdateCandidate, ModpackUpdateCheck, ModpackUpdateReport, ModpackUpdateService,
};
pub use modrinth::{
    InstalledModFile, ModrinthClient, ModrinthDependency, ModrinthFile, ModrinthGalleryImage,
    ModrinthProjectDetail, ModrinthSearchHit, ModrinthSearchParams, ModrinthSearchResult,
    ModrinthVersion,
};
pub use pack_registry::{
    detect_export_origin, detect_installed_pack, is_verified_or_imported_modpack,
    AtLauncherManagedFile, AtLauncherPackRecord, AtLauncherPackRegistry, CurseForgePackRecord,
    CurseForgePackRegistry, FtbManagedFile, FtbPackRecord, FtbPackRegistry, InstalledPackOrigin,
    InstanceExportOrigin, ModrinthPackRecord, ModrinthPackRegistry, TechnicManagedFile,
    TechnicPackRecord, TechnicPackRegistry,
};
pub use technic::{
    detect_loader_from_modpack_jar, SolderBuildInfo, SolderModEntry, SolderPackInfo, TechnicClient,
    TechnicModpackDetail, TechnicModpackSummary,
};
pub use tournament::{
    format_retirement_remaining, LoadedTournamentManifest, MccHudConfig, RetiredTournamentInstance,
    TournamentClientHints, TournamentContentEntry, TournamentDefaultConfig, TournamentLocalStatus,
    TournamentManifest, TournamentManifestSource, TournamentRetirementReport,
    TournamentServerConfig, TournamentService, TournamentSyncOptions, TournamentSyncReport,
    DEFAULT_TOURNAMENT_FALLBACK_URL, DEFAULT_TOURNAMENT_INSTANCE_ID,
    DEFAULT_TOURNAMENT_INSTANCE_NAME, DEFAULT_TOURNAMENT_MANIFEST_URL,
    TOURNAMENT_RETIREMENT_GRACE_SECS, TOURNAMENT_SCHEMA_VERSION, TOURNAMENT_TAG,
    VANILLA_FALLBACK_TAG,
};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("No compatible version found for '{project}' (MC {game_version}, loader {loader})")]
    NoCompatibleVersion {
        project: String,
        game_version: String,
        loader: String,
    },
    #[error("CurseForge API key is not configured (set CURSEFORGE_API_KEY)")]
    MissingApiKey,
    #[error("Third-party distribution is disabled for '{file_name}' (mod {mod_id}, file {file_id}). Download manually at: {website_url}")]
    ManualDownloadRequired {
        mod_id: u64,
        file_id: u64,
        file_name: String,
        website_url: String,
    },
    #[error("Provider HTTP error (HTTP {status}): {message}")]
    ApiError { status: u16, message: String },
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("SQLite cache error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("Network error: {0}")]
    Net(#[from] mcw_net::NetError),
    #[error("Tournament error: {0}")]
    Tournament(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, ProviderError>;
